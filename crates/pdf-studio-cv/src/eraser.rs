use serde::{Deserialize, Serialize};

const DEFAULT_FEATHER_PX: f32 = 1.5;
const GROW_PX: f32 = 2.0;
const EDGE_PX: f32 = 1.5;
const RING_PX: f32 = 7.0;
const MAX_SAMPLES: usize = 90;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ErasePoint {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feather: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EraseMode {
    Erase,
    Restore,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanEraseStroke {
    pub pts: Vec<ErasePoint>,
    #[serde(default)]
    pub mode: Option<EraseMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feather: Option<f32>,
}

#[inline]
fn hash01(x: i32, y: i32) -> f32 {
    let mut n = x.wrapping_mul(374_761_393).wrapping_add(y.wrapping_mul(668_265_263)) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) as f32) / 4_294_967_296.0
}

#[inline]
fn clamp_byte(v: f32) -> u8 {
    if v <= 0.0 {
        0
    } else if v >= 255.0 {
        255
    } else {
        v.round() as u8
    }
}

fn det3(a: &[[f64; 3]; 3]) -> f64 {
    a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
}

pub fn apply_erase_strokes_rgba(
    rgba: &mut [u8],
    original_rgba: Option<&[u8]>,
    w: usize,
    h: usize,
    strokes: &[ScanEraseStroke],
) {
    if w < 3 || h < 3 || rgba.len() < w * h * 4 {
        return;
    }
    for stroke in strokes {
        if stroke.pts.is_empty() {
            continue;
        }
        match (stroke.mode.unwrap_or(EraseMode::Erase), original_rgba) {
            (EraseMode::Restore, Some(orig)) if orig.len() >= w * h * 4 => {
                restore_stroke_region(rgba, orig, w, h, stroke);
            }
            (EraseMode::Erase, _) => {
                let min_dim = (w.min(h)) as f32;
                for p in &stroke.pts {
                    let r = (p.r * min_dim).max(0.75) + GROW_PX;
                    fill_dab(rgba, w, h, p.x * (w as f32), p.y * (h as f32), r);
                }
            }
            _ => {}
        }
    }
}

fn restore_stroke_region(
    rgba: &mut [u8],
    orig: &[u8],
    w: usize,
    h: usize,
    stroke: &ScanEraseStroke,
) {
    let min_dim = (w.min(h)) as f32;
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for p in &stroke.pts {
        let rpx = p.r * min_dim;
        let x = p.x * (w as f32);
        let y = p.y * (h as f32);
        min_x = min_x.min(x - rpx);
        min_y = min_y.min(y - rpx);
        max_x = max_x.max(x + rpx);
        max_y = max_y.max(y + rpx);
    }

    let x0 = ((min_x.floor() as isize) - 2).max(0) as usize;
    let y0 = ((min_y.floor() as isize) - 2).max(0) as usize;
    let x1 = ((max_x.ceil() as isize) + 2).min((w as isize) - 1) as usize;
    let y1 = ((max_y.ceil() as isize) + 2).min((h as isize) - 1) as usize;
    if x1 < x0 || y1 < y0 {
        return;
    }
    let rw = x1 - x0 + 1;
    let rh = y1 - y0 + 1;

    let mut mask = vec![0.0f32; rw * rh];
    for p in &stroke.pts {
        let cx = p.x * (w as f32) - (x0 as f32);
        let cy = p.y * (h as f32) - (y0 as f32);
        let radius = (p.r * min_dim).max(0.5);
        let feather_px = p
            .feather
            .or(stroke.feather)
            .unwrap_or(DEFAULT_FEATHER_PX)
            .max(0.25);
        let outer = radius + feather_px;
        let y_from = ((cy - outer).ceil() as isize).max(0) as usize;
        let y_to = ((cy + outer).floor() as isize).min((rh as isize) - 1) as usize;
        for yy in y_from..=y_to {
            let dy = (yy as f32) - cy;
            let x_span = (outer * outer - dy * dy).max(0.0).sqrt();
            let x_from = ((cx - x_span).ceil() as isize).max(0) as usize;
            let x_to = ((cx + x_span).floor() as isize).min((rw as isize) - 1) as usize;
            for xx in x_from..=x_to {
                let dist = ((xx as f32) - cx).hypot(dy);
                let alpha = if dist <= radius {
                    1.0
                } else {
                    (1.0 - (dist - radius) / feather_px).max(0.0)
                };
                let idx = yy * rw + xx;
                if alpha > mask[idx] {
                    mask[idx] = alpha;
                }
            }
        }
    }

    for yy in 0..rh {
        for xx in 0..rw {
            let alpha = mask[yy * rw + xx];
            if alpha <= 0.0 {
                continue;
            }
            let p4 = ((y0 + yy) * w + (x0 + xx)) * 4;
            for c in 0..3 {
                let cur = rgba[p4 + c] as f32;
                let src = orig[p4 + c] as f32;
                rgba[p4 + c] = clamp_byte(cur + (src - cur) * alpha);
            }
        }
    }
}

fn fill_dab(rgba: &mut [u8], w: usize, h: usize, cx: f32, cy: f32, r: f32) {
    let outer = r + RING_PX;
    let x0 = ((cx - outer).floor() as isize).max(0) as usize;
    let y0 = ((cy - outer).floor() as isize).max(0) as usize;
    let x1 = ((cx + outer).ceil() as isize).min((w as isize) - 1) as usize;
    let y1 = ((cy + outer).ceil() as isize).min((h as isize) - 1) as usize;
    if x1 < x0 + 2 || y1 < y0 + 2 {
        return;
    }
    let rw = x1 - x0 + 1;
    let rh = y1 - y0 + 1;

    let lcx = cx - (x0 as f32);
    let lcy = cy - (y0 as f32);
    let inner = r + EDGE_PX + 1.0;
    let inner2 = inner * inner;
    let outer2 = outer * outer;

    let mut ring_coords: Vec<(usize, usize)> = Vec::new();
    let mut ring_luma: Vec<f32> = Vec::new();

    for y in 0..rh {
        for x in 0..rw {
            let dx = (x as f32) - lcx;
            let dy = (y as f32) - lcy;
            let d2 = dx * dx + dy * dy;
            if d2 < inner2 || d2 > outer2 {
                continue;
            }
            let p4 = ((y0 + y) * w + (x0 + x)) * 4;
            let luma =
                ((rgba[p4] as u32 * 77 + rgba[p4 + 1] as u32 * 150 + rgba[p4 + 2] as u32 * 29) >> 8)
                    as f32;
            ring_coords.push((x, y));
            ring_luma.push(luma);
        }
    }
    if ring_coords.len() < 6 {
        return;
    }

    let mut sorted = ring_luma.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let ref_luma = sorted[((sorted.len() as f32) * 0.7) as usize];
    let hi = sorted[((sorted.len() as f32) * 0.85) as usize];
    let lo = sorted[((sorted.len() as f32) * 0.55) as usize];
    let spread = ((hi - lo) * 2.0).max(6.0);
    let min_luma = ref_luma - spread - 6.0;

    let mut paper: Vec<(usize, usize)> = ring_coords
        .iter()
        .copied()
        .zip(ring_luma.iter().copied())
        .filter_map(|(pt, l)| if l >= min_luma { Some(pt) } else { None })
        .collect();
    if paper.len() < 6 {
        paper = ring_coords;
    }
    if paper.len() > MAX_SAMPLES {
        let step = (paper.len() as f32) / (MAX_SAMPLES as f32);
        paper = (0..MAX_SAMPLES)
            .map(|k| paper[((k as f32) * step).floor() as usize])
            .collect();
    }
    let m = paper.len();

    let mut sx = vec![0.0f32; m];
    let mut sy = vec![0.0f32; m];
    let mut sv = vec![[0.0f32; 3]; m];
    let mut sxx = 0.0f64;
    let mut sxy = 0.0f64;
    let mut syy = 0.0f64;
    let mut sx1 = 0.0f64;
    let mut sy1 = 0.0f64;

    for (k, &(px, py)) in paper.iter().enumerate() {
        let dx = (px as f32) - lcx;
        let dy = (py as f32) - lcy;
        sx[k] = dx;
        sy[k] = dy;
        let p4 = ((y0 + py) * w + (x0 + px)) * 4;
        sv[k] = [rgba[p4] as f32, rgba[p4 + 1] as f32, rgba[p4 + 2] as f32];
        let dxf = dx as f64;
        let dyf = dy as f64;
        sxx += dxf * dxf;
        sxy += dxf * dyf;
        syy += dyf * dyf;
        sx1 += dxf;
        sy1 += dyf;
    }

    let mat_a = [
        [m as f64, sx1, sy1],
        [sx1, sxx, sxy],
        [sy1, sxy, syy],
    ];
    let det_a = det3(&mat_a);
    let mut plane = [[0.0f32; 3]; 3];

    for c in 0..3 {
        let mut b0 = 0.0f64;
        let mut bx = 0.0f64;
        let mut by = 0.0f64;
        for k in 0..m {
            let v = sv[k][c] as f64;
            b0 += v;
            bx += v * (sx[k] as f64);
            by += v * (sy[k] as f64);
        }
        if det_a.abs() < 1e-3 {
            plane[c] = [(b0 / (m as f64)) as f32, 0.0, 0.0];
        } else {
            let rhs = [b0, bx, by];
            let replace_col = |col_idx: usize| -> [[f64; 3]; 3] {
                let mut m3 = mat_a;
                for row in 0..3 {
                    m3[row][col_idx] = rhs[row];
                }
                m3
            };
            plane[c] = [
                (det3(&replace_col(0)) / det_a) as f32,
                (det3(&replace_col(1)) / det_a) as f32,
                (det3(&replace_col(2)) / det_a) as f32,
            ];
        }
    }

    let mut grain = vec![[0.0f32; 3]; m];
    let mut grain_energy = 0.0f32;
    for k in 0..m {
        for c in 0..3 {
            let res = sv[k][c] - (plane[c][0] + plane[c][1] * sx[k] + plane[c][2] * sy[k]);
            grain[k][c] = res;
            grain_energy += res * res;
        }
    }
    let grain_std = (grain_energy / ((m * 3) as f32)).sqrt();
    let clamp_grain = (grain_std * 3.0).max(4.0);

    let hole = r + EDGE_PX;
    for y in 0..rh {
        for x in 0..rw {
            let dx = (x as f32) - lcx;
            let dy = (y as f32) - lcy;
            let dist = dx.hypot(dy);
            if dist > hole {
                continue;
            }
            let alpha = if dist <= r {
                1.0
            } else {
                1.0 - (dist - r) / EDGE_PX
            };
            let mut wsum = 0.0f32;
            let mut cr = 0.0f32;
            let mut cg = 0.0f32;
            let mut cb = 0.0f32;
            for k in 0..m {
                let ex = sx[k] - dx;
                let ey = sy[k] - dy;
                let wt = 1.0 / (ex * ex + ey * ey + 1.0);
                let w2 = wt * wt;
                wsum += w2;
                cr += sv[k][0] * w2;
                cg += sv[k][1] * w2;
                cb += sv[k][2] * w2;
            }
            cr /= wsum;
            cg /= wsum;
            cb /= wsum;

            let g_idx = ((hash01((x0 + x) as i32, (y0 + y) as i32) * (m as f32)).floor() as usize)
                .min(m - 1);
            let gr = grain[g_idx][0].clamp(-clamp_grain, clamp_grain);
            let gg = grain[g_idx][1].clamp(-clamp_grain, clamp_grain);
            let gb = grain[g_idx][2].clamp(-clamp_grain, clamp_grain);

            let p4 = ((y0 + y) * w + (x0 + x)) * 4;
            rgba[p4] = clamp_byte((rgba[p4] as f32) + (cr + gr - (rgba[p4] as f32)) * alpha);
            rgba[p4 + 1] =
                clamp_byte((rgba[p4 + 1] as f32) + (cg + gg - (rgba[p4 + 1] as f32)) * alpha);
            rgba[p4 + 2] =
                clamp_byte((rgba[p4 + 2] as f32) + (cb + gb - (rgba[p4 + 2] as f32)) * alpha);
        }
    }
}
