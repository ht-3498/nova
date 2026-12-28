struct ScreenUniform {
    viewport_size: vec2<f32>,
    pad: vec2<f32>
}

@group(0) @binding(0) var<uniform> screen: ScreenUniform;
@group(1) @binding(0) var glyph_tex: texture_2d<f32>;
@group(1) @binding(1) var glyph_samp: sampler;

struct VsIn {
    @builtin(vertex_index) vid: u32,
    @location(0) pos: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) uv_min: vec2<f32>,
    @location(3) uv_max: vec2<f32>,
    @location(4) color: vec4<f32>
}

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>
}

@vertex
fn vs_main(input: VsIn) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0)
    );
    let c = corners[input.vid];
    let px = input.pos + c * input.size;
    let ndc = vec2<f32>(
        (px.x / screen.viewport_size.x) * 2.0 - 1.0,
        1.0 - (px.y / screen.viewport_size.y) * 2.0
    );
    var out: VsOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = mix(input.uv_min, input.uv_max, c);
    out.color = input.color;
    return out;
}

@fragment
fn fs_main(input: VsOut) -> @location(0) vec4<f32> {
    let a = textureSample(glyph_tex, glyph_samp, input.uv).r;
    if (a < 0.2) { discard; }
    return vec4<f32>(input.color.rgb, input.color.a * a);
}