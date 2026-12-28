use bytemuck::{Pod, Zeroable};
use crate::compositor::font::{FONT_H, FONT_W};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct GlyphInstance {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    pub color: [f32; 4],
}

pub fn push_text(out: &mut Vec<GlyphInstance>, text: &str, x: f32, y: f32, scale: f32, color: [f32; 4]) {
    let cell_w = 8.0 * scale;
    let cell_h = 8.0 * scale;
    let mut cx = x;
    for ch in text.bytes() {
        let code = if ch < 128 { ch } else { b'?' };
        let gx = (code % 16) as f32 * 8.0;
        let gy = (code / 16) as f32 * 8.0;
        let uv_min = [gx / FONT_W as f32, gy / FONT_H as f32];
        let uv_max = [(gx + 8.0) / FONT_W as f32, (gy + 8.0) / FONT_H as f32];
        out.push(GlyphInstance {
            pos: [cx, y],
            size: [cell_w, cell_h],
            uv_min,
            uv_max,
            color,
        });
        cx += cell_w;
    }
}
