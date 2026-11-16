use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Pt2 {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScanQuad {
    pub tl: Pt2,
    pub tr: Pt2,
    pub br: Pt2,
    pub bl: Pt2,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScanHexagon {
    pub tl: Pt2,
    pub tc: Pt2,
    pub tr: Pt2,
    pub br: Pt2,
    pub bc: Pt2,
    pub bl: Pt2,
}

pub fn is_sane_quad(quad: &ScanQuad) -> bool {
    let p = [quad.tl, quad.tr, quad.br, quad.bl];
    let mut sign = 0i32;
    for i in 0..4 {
        let a = p[i];
        let b = p[(i + 1) % 4];
        let c = p[(i + 2) % 4];
        let cross = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
        let s = if cross > 0.0 {
            1
        } else if cross < 0.0 {
            -1
        } else {
            0
        };
        if s == 0 {
            return false;
        }
        if sign == 0 {
            sign = s;
        } else if s != sign {
            return false;
        }
    }
    let sides = [
        (p[1].x - p[0].x).hypot(p[1].y - p[0].y),
        (p[2].x - p[1].x).hypot(p[2].y - p[1].y),
        (p[3].x - p[2].x).hypot(p[3].y - p[2].y),
        (p[0].x - p[3].x).hypot(p[0].y - p[3].y),
    ];
    sides.into_iter().fold(f32::INFINITY, f32::min) >= 0.15
}

#[inline]
fn sample_bilinear_rgba(src: &[u8], w: usize, h: usize, fx: f32, fy: f32) -> [u8; 4] {
    let x = fx.clamp(0.0, (w.saturating_sub(1)) as f32);
    let y = fy.clamp(0.0, (h.saturating_sub(1)) as f32);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = x - (x0 as f32);
    let ty = y - (y0 as f32);

    let p00 = (y0 * w + x0) * 4;
    let p10 = (y0 * w + x1) * 4;
    let p01 = (y1 * w + x0) * 4;
    let p11 = (y1 * w + x1) * 4;

    let mut out = [255u8; 4];
    for c in 0..3 {
        let top = (src[p00 + c] as f32) * (1.0 - tx) + (src[p10 + c] as f32) * tx;
        let bot = (src[p01 + c] as f32) * (1.0 - tx) + (src[p11 + c] as f32) * tx;
        let val = top * (1.0 - ty) + bot * ty;
        out[c] = val.round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// Bilinear/coons perspective de-warp of an RGBA buffer for both 4-point quads
/// and 6-point curved book-gutter hexagons.
pub fn warp_quad_rgba(
    src: &[u8],
    src_w: usize,
    src_h: usize,
    quad: &ScanQuad,
    hex: Option<&ScanHexagon>,
) -> (Vec<u8>, usize, usize) {
    let px = |p: Pt2| Pt2 {
        x: p.x.clamp(0.0, 1.0) * (src_w as f32),
        y: p.y.clamp(0.0, 1.0) * (src_h as f32),
    };
    let p0 = px(quad.tl);
    let p1 = px(quad.tr);
    let p2 = px(quad.br);
    let p3 = px(quad.bl);

    let dist = |a: Pt2, b: Pt2| (a.x - b.x).hypot(a.y - b.y);
    let out_w = (dist(p0, p1).max(dist(p3, p2)).round() as usize).max(8);
    let out_h = (dist(p0, p3).max(dist(p1, p2)).round() as usize).max(8);

    let mut out = vec![255u8; out_w * out_h * 4];

    if let Some(hx) = hex {
        let s_tl = px(hx.tl);
        let s_tc = px(hx.tc);
        let s_tr = px(hx.tr);
        let s_br = px(hx.br);
        let s_bc = px(hx.bc);
        let s_bl = px(hx.bl);

        let top_split = dist(s_tl, s_tc) / (dist(s_tl, s_tc) + dist(s_tc, s_tr)).max(1e-6);
        let bot_split = dist(s_bl, s_bc) / (dist(s_bl, s_bc) + dist(s_bc, s_br)).max(1e-6);

        let edge_pt = |a: Pt2, m: Pt2, b: Pt2, split: f32, u: f32| -> Pt2 {
            if u <= split {
                let t = (u / split.max(1e-6)).clamp(0.0, 1.0);
                Pt2 {
                    x: a.x + (m.x - a.x) * t,
                    y: a.y + (m.y - a.y) * t,
                }
            } else {
                let t = ((u - split) / (1.0 - split).max(1e-6)).clamp(0.0, 1.0);
                Pt2 {
                    x: m.x + (b.x - m.x) * t,
                    y: m.y + (b.y - m.y) * t,
                }
            }
        };

        for y in 0..out_h {
            let v = (y as f32) / ((out_h - 1).max(1) as f32);
            for x in 0..out_w {
                let u = (x as f32) / ((out_w - 1).max(1) as f32);
                let top = edge_pt(s_tl, s_tc, s_tr, top_split, u);
                let bot = edge_pt(s_bl, s_bc, s_br, bot_split, u);
                let sx = top.x * (1.0 - v) + bot.x * v;
                let sy = top.y * (1.0 - v) + bot.y * v;
                let rgba = sample_bilinear_rgba(src, src_w, src_h, sx, sy);
                let idx = (y * out_w + x) * 4;
                out[idx..idx + 4].copy_from_slice(&rgba);
            }
        }
        return (out, out_w, out_h);
    }

    for y in 0..out_h {
        let v = (y as f32) / ((out_h - 1).max(1) as f32);
        for x in 0..out_w {
            let u = (x as f32) / ((out_w - 1).max(1) as f32);
            let sx = (1.0 - u) * (1.0 - v) * p0.x
                + u * (1.0 - v) * p1.x
                + u * v * p2.x
                + (1.0 - u) * v * p3.x;
            let sy = (1.0 - u) * (1.0 - v) * p0.y
                + u * (1.0 - v) * p1.y
                + u * v * p2.y
                + (1.0 - u) * v * p3.y;
            let rgba = sample_bilinear_rgba(src, src_w, src_h, sx, sy);
            let idx = (y * out_w + x) * 4;
            out[idx..idx + 4].copy_from_slice(&rgba);
        }
    }
    (out, out_w, out_h)
}
