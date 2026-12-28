struct ScreenUniform {
    viewport_size: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> screen: ScreenUniform;
@group(1) @binding(0) var font_tex: texture_2d<f32>;
@group(1) @binding(1) var font_sampler: sampler;

struct RectIn {
    @location(0) pos: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) radius: f32,
    @location(3) color: vec4<f32>,
};

struct RectOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local_pos: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) radius: f32,
    @location(3) color: vec4<f32>,
};

fn sd_round_rect(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r, r);
    return length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, inst: RectIn) -> RectOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0)
    );
    let uv = corners[vid];
    let px = inst.pos + uv * inst.size;
    let ndc = vec2<f32>(
        (px.x / screen.viewport_size.x) * 2.0 - 1.0,
        1.0 - (px.y / screen.viewport_size.y) * 2.0
    );
    var out: RectOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    out.local_pos = uv * inst.size;
    out.size = inst.size;
    out.radius = inst.radius;
    out.color = inst.color;
    return out;
}

@fragment
fn fs_main(in: RectOut) -> @location(0) vec4<f32> {
    let half = in.size * 0.5;
    let p = in.local_pos - half;
    let r = min(in.radius, min(half.x, half.y));
    let d = sd_round_rect(p, half, r);
    let alpha = 1.0 - smoothstep(-0.75, 0.75, d);
    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}

struct GlyphIn {
    @location(0) pos: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) uv_min: vec2<f32>,
    @location(3) uv_max: vec2<f32>,
    @location(4) color: vec4<f32>,
};

struct GlyphOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_glyph(@builtin(vertex_index) vid: u32, inst: GlyphIn) -> GlyphOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0)
    );
    let u = corners[vid];
    let px = inst.pos + u * inst.size;
    let ndc = vec2<f32>(
        (px.x / screen.viewport_size.x) * 2.0 - 1.0,
        1.0 - (px.y / screen.viewport_size.y) * 2.0
    );
    var out: GlyphOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = mix(inst.uv_min, inst.uv_max, u);
    out.color = inst.color;
    return out;
}

@fragment
fn fs_glyph(in: GlyphOut) -> @location(0) vec4<f32> {
    let sample = textureSample(font_tex, font_sampler, in.uv);
    let a = sample.a * in.color.a;
    if (a < 0.05) {
        discard;
    }
    return vec4<f32>(in.color.rgb, a);
}
