use crate::filters::box_blur_channel;
use crate::warp::{Pt2, ScanQuad};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy)]
struct Line2D {
    a: f32,
    b: f32,
    c: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedDocumentSpread {
    pub full_quad: ScanQuad,
    pub is_two_page: bool,
    pub side_a_quad: Option<ScanQuad>,
    pub side_b_quad: Option<ScanQuad>,
}

struct Mulberry32 {
    state: u32,
}

impl Mulberry32 {
    fn new() -> Self {
        Self { state: 0x9e37_79b9 }
    }
    fn next_f32(&mut self) -> f32 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = (self.state ^ (self.state >> 15)).wrapping_mul(1 | self.state);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) as f32) / 4_294_967_296.0
    }
}

pub fn polygon_area(pts: &[Pt2]) -> f32 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    let mut a = 0.0f32;
    for i in 0..n {
        let j = (i + 1) % n;
        a += pts[i].x * pts[j].y - pts[j].x * pts[i].y;
    }
    a.abs() * 0.5
}

pub fn convex_hull(pts: &[Pt2]) -> Vec<Pt2> {
    if pts.len() <= 3 {
        return pts.to_vec();
    }
    let mut sorted = pts.to_vec();
    sorted.sort_by(|a, b| {
        a.x.partial_cmp(&b.x)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
    });
    let cross = |o: Pt2, a: Pt2, b: Pt2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);

    let mut lower: Vec<Pt2> = Vec::new();
    for &p in &sorted {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }

    let mut upper: Vec<Pt2> = Vec::new();
    for &p in sorted.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }

    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

pub fn order_quad_corners(pts: [Pt2; 4]) -> [Pt2; 4] {
    let cx = (pts[0].x + pts[1].x + pts[2].x + pts[3].x) * 0.25;
    let cy = (pts[0].y + pts[1].y + pts[2].y + pts[3].y) * 0.25;
    let mut sorted = pts;
    sorted.sort_by(|a, b| {
        let aa = (a.y - cy).atan2(a.x - cx);
        let bb = (b.y - cy).atan2(b.x - cx);
        aa.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut best_tl = 0usize;
    let mut min_sum = f32::INFINITY;
    for (i, p) in sorted.iter().enumerate() {
        let s = p.x + p.y;
        if s < min_sum {
            min_sum = s;
            best_tl = i;
        }
    }
    [
        sorted[best_tl],
        sorted[(best_tl + 1) % 4],
        sorted[(best_tl + 2) % 4],
        sorted[(best_tl + 3) % 4],
    ]
}

fn is_convex_quad(q: &[Pt2; 4]) -> bool {
    let mut sign = 0i32;
    for i in 0..4 {
        let a = q[i];
        let b = q[(i + 1) % 4];
        let c = q[(i + 2) % 4];
        let cross = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
        let s = if cross > 1e-4 {
            1
        } else if cross < -1e-4 {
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
    true
}

fn quad_angles_score(q: &[Pt2; 4]) -> f32 {
    let mut score = 1.0f32;
    for i in 0..4 {
        let prev = q[(i + 3) % 4];
        let curr = q[i];
        let next = q[(i + 1) % 4];
        let v1x = prev.x - curr.x;
        let v1y = prev.y - curr.y;
        let v2x = next.x - curr.x;
        let v2y = next.y - curr.y;
        let len1 = v1x.hypot(v1y);
        let len2 = v2x.hypot(v2y);
        if len1 < 1e-4 || len2 < 1e-4 {
            return 0.0;
        }
        let cos_t = ((v1x * v2x + v1y * v2y) / (len1 * len2)).clamp(-1.0, 1.0);
        let deg = cos_t.acos().to_degrees();
        if !(35.0..=145.0).contains(&deg) {
            return 0.0;
        }
        score *= deg.to_radians().sin();
    }
    score
}

fn intersect_lines(l1: Line2D, l2: Line2D) -> Option<Pt2> {
    let det = l1.a * l2.b - l1.b * l2.a;
    if det.abs() < 1e-5 {
        return None;
    }
    Some(Pt2 {
        x: (l1.b * l2.c - l2.b * l1.c) / det,
        y: (l2.a * l1.c - l1.a * l2.c) / det,
    })
}

fn fit_line_least_squares(pts: &[Pt2]) -> Option<Line2D> {
    if pts.len() < 2 {
        return None;
    }
    let n = pts.len() as f32;
    let mx: f32 = pts.iter().map(|p| p.x).sum::<f32>() / n;
    let my: f32 = pts.iter().map(|p| p.y).sum::<f32>() / n;
    let mut cov_xx = 0.0f32;
    let mut cov_xy = 0.0f32;
    let mut cov_yy = 0.0f32;
    for p in pts {
        let rx = p.x - mx;
        let ry = p.y - my;
        cov_xx += rx * rx;
        cov_xy += rx * ry;
        cov_yy += ry * ry;
    }
    let theta = 0.5 * (2.0 * cov_xy).atan2(cov_xx - cov_yy);
    let a = -theta.sin();
    let b = theta.cos();
    let c = -(a * mx + b * my);
    Some(Line2D { a, b, c })
}

fn fit_line_ransac(
    pts: &[Pt2],
    is_horizontal: bool,
    dist_threshold: f32,
    rng: &mut Mulberry32,
) -> Option<Line2D> {
    if pts.len() < 5 {
        return None;
    }
    let n = pts.len();
    let mut best_inliers = 0usize;
    let mut best_line: Option<Line2D> = None;

    for _ in 0..220 {
        let idx1 = ((rng.next_f32() * (n as f32)).floor() as usize).min(n - 1);
        let mut idx2 = ((rng.next_f32() * (n as f32)).floor() as usize).min(n - 1);
        if idx1 == idx2 {
            idx2 = (idx1 + 1) % n;
        }
        let p1 = pts[idx1];
        let p2 = pts[idx2];
        let dx = p2.x - p1.x;
        let dy = p2.y - p1.y;
        let len = dx.hypot(dy);
        if len < 10.0 {
            continue;
        }
        if is_horizontal && (dy / len).abs() > 0.6 {
            continue;
        }
        if !is_horizontal && (dx / len).abs() > 0.6 {
            continue;
        }
        let la = -dy / len;
        let lb = dx / len;
        let lc = -(la * p1.x + lb * p1.y);
        let inliers = pts
            .iter()
            .filter(|p| (la * p.x + lb * p.y + lc).abs() <= dist_threshold)
            .count();
        if inliers > best_inliers {
            best_inliers = inliers;
            best_line = Some(Line2D {
                a: la,
                b: lb,
                c: lc,
            });
        }
    }

    if let Some(bl) = best_line {
        if best_inliers >= (((n as f32) * 0.22).round() as usize).max(5) {
            let inlier_pts: Vec<Pt2> = pts
                .iter()
                .copied()
                .filter(|p| (bl.a * p.x + bl.b * p.y + bl.c).abs() <= dist_threshold * 1.5)
                .collect();
            return fit_line_least_squares(&inlier_pts);
        }
    }
    None
}

fn quad_from_4_lines(
    top: Line2D,
    right: Line2D,
    bottom: Line2D,
    left: Line2D,
) -> Option<[Pt2; 4]> {
    let tl = intersect_lines(top, left)?;
    let tr = intersect_lines(top, right)?;
    let br = intersect_lines(bottom, right)?;
    let bl = intersect_lines(bottom, left)?;
    let q = order_quad_corners([tl, tr, br, bl]);
    if !is_convex_quad(&q) || quad_angles_score(&q) <= 0.0 {
        return None;
    }
    Some(q)
}

pub struct EdgeField {
    pub w: usize,
    pub h: usize,
    pub gray: Vec<u8>,
    pub horiz_edge_grad: Vec<f32>,
    pub vert_edge_grad: Vec<f32>,
    pub blur_bg: Vec<f32>,
    pub horiz_mag_ref: f32,
    pub vert_mag_ref: f32,
    pub border_luma: f32,
}

impl EdgeField {
    pub fn from_rgba(rgba: &[u8], w: usize, h: usize) -> Self {
        let n = w * h;
        let mut r_ch = vec![0.0f32; n];
        let mut g_ch = vec![0.0f32; n];
        let mut b_ch = vec![0.0f32; n];
        let mut gray = vec![0u8; n];

        for i in 0..n {
            let r = rgba[i * 4] as u32;
            let g = rgba[i * 4 + 1] as u32;
            let b = rgba[i * 4 + 2] as u32;
            r_ch[i] = r as f32;
            g_ch[i] = g as f32;
            b_ch[i] = b as f32;
            gray[i] = ((r * 77 + g * 150 + b * 29) >> 8) as u8;
        }

        let mut smooth = vec![0.0f32; n];
        for y in 1..h.saturating_sub(1) {
            let rp = (y - 1) * w;
            let rc = y * w;
            let rn = (y + 1) * w;
            for x in 1..w.saturating_sub(1) {
                smooth[rc + x] = ((gray[rp + x - 1] as u32)
                    + 2 * (gray[rp + x] as u32)
                    + (gray[rp + x + 1] as u32)
                    + 2 * (gray[rc + x - 1] as u32)
                    + 4 * (gray[rc + x] as u32)
                    + 2 * (gray[rc + x + 1] as u32)
                    + (gray[rn + x - 1] as u32)
                    + 2 * (gray[rn + x] as u32)
                    + (gray[rn + x + 1] as u32)) as f32
                    / 16.0;
            }
        }

        let bg_r = (((w.min(h) as f32) / 24.0).round() as usize).max(4);
        let blur_bg = box_blur_channel(&smooth, w, h, bg_r);

        let mut horiz_edge_grad = vec![0.0f32; n];
        let mut vert_edge_grad = vec![0.0f32; n];
        let mut h_sum = 0.0f64;
        let mut v_sum = 0.0f64;
        let mut cnt = 0usize;

        let sobel = |plane: &[f32], rp: usize, rc: usize, rn: usize, x: usize| -> (f32, f32) {
            let gx = -plane[rp + x - 1] + plane[rp + x + 1]
                - 2.0 * plane[rc + x - 1]
                + 2.0 * plane[rc + x + 1]
                - plane[rn + x - 1]
                + plane[rn + x + 1];
            let gy = -plane[rp + x - 1] - 2.0 * plane[rp + x] - plane[rp + x + 1]
                + plane[rn + x - 1]
                + 2.0 * plane[rn + x]
                + plane[rn + x + 1];
            (gx, gy)
        };

        for y in 1..h.saturating_sub(1) {
            let rp = (y - 1) * w;
            let rc = y * w;
            let rn = (y + 1) * w;
            for x in 1..w.saturating_sub(1) {
                let (gxl, gyl) = sobel(&smooth, rp, rc, rn, x);
                let (gxr, gyr) = sobel(&r_ch, rp, rc, rn, x);
                let (gxg, gyg) = sobel(&g_ch, rp, rc, rn, x);
                let (gxb, gyb) = sobel(&b_ch, rp, rc, rn, x);

                let abs_gx = gxl.abs().max(gxr.abs()).max(gxg.abs()).max(gxb.abs());
                let abs_gy = gyl.abs().max(gyr.abs()).max(gyg.abs()).max(gyb.abs());

                let h_factor = abs_gy / (abs_gy.hypot(abs_gx * 0.65) + 1e-4);
                let h_grad = abs_gy * (0.35 + 0.65 * h_factor);
                let v_factor = abs_gx / (abs_gx.hypot(abs_gy * 0.65) + 1e-4);
                let v_grad = abs_gx * (0.35 + 0.65 * v_factor);

                horiz_edge_grad[rc + x] = h_grad;
                vert_edge_grad[rc + x] = v_grad;

                if x > 8 && x + 8 < w && y > 8 && y + 8 < h {
                    h_sum += h_grad as f64;
                    v_sum += v_grad as f64;
                    cnt += 1;
                }
            }
        }

        let avg_h = if cnt > 0 {
            (h_sum / (cnt as f64)) as f32
        } else {
            20.0
        };
        let avg_v = if cnt > 0 {
            (v_sum / (cnt as f64)) as f32
        } else {
            20.0
        };

        let mut b_luma = 0.0f64;
        let mut b_cnt = 0usize;
        for x in 0..w {
            b_luma += (gray[x] as f64) + (gray[(h - 1) * w + x] as f64);
            b_cnt += 2;
        }
        for y in 1..h.saturating_sub(1) {
            b_luma += (gray[y * w] as f64) + (gray[y * w + w - 1] as f64);
            b_cnt += 2;
        }

        Self {
            w,
            h,
            gray,
            horiz_edge_grad,
            vert_edge_grad,
            blur_bg,
            horiz_mag_ref: (avg_h * 2.2).max(22.0),
            vert_mag_ref: (avg_v * 2.2).max(22.0),
            border_luma: if b_cnt > 0 {
                (b_luma / (b_cnt as f64)) as f32
            } else {
                128.0
            },
        }
    }

    fn compute_page_polarity(&self) -> f32 {
        let probes = [
            (0.40, 0.60, 0.40, 0.60),
            (0.18, 0.38, 0.35, 0.65),
            (0.62, 0.82, 0.35, 0.65),
            (0.35, 0.65, 0.18, 0.38),
            (0.35, 0.65, 0.62, 0.82),
        ];
        let mut best_pol = 0.0f32;
        let mut max_abs = 0.0f32;
        for (x0f, x1f, y0f, y1f) in probes {
            let x0 = ((self.w as f32) * x0f).round() as usize;
            let x1 = (((self.w as f32) * x1f).round() as usize).min(self.w);
            let y0 = ((self.h as f32) * y0f).round() as usize;
            let y1 = (((self.h as f32) * y1f).round() as usize).min(self.h);
            let mut sum = 0u64;
            let mut cnt = 0usize;
            for yy in y0..y1 {
                for xx in x0..x1 {
                    sum += self.gray[yy * self.w + xx] as u64;
                    cnt += 1;
                }
            }
            if cnt > 0 {
                let pol = (sum as f32) / (cnt as f32) - self.border_luma;
                if pol.abs() > max_abs {
                    max_abs = pol.abs();
                    best_pol = pol;
                }
            }
        }
        best_pol
    }
}

fn run_directional_inward_scan(
    f: &EdgeField,
    min_grad_fraction: f32,
    rng: &mut Mulberry32,
) -> Option<[Pt2; 4]> {
    let w = f.w;
    let h = f.h;
    if w < 24 || h < 24 {
        return None;
    }
    let top_t = (f.horiz_mag_ref * min_grad_fraction).max(12.0);
    let left_t = (f.vert_mag_ref * min_grad_fraction).max(12.0);
    let pol = f.compute_page_polarity();

    let pad_x = (((w as f32) * 0.02).round() as usize).max(4);
    let pad_y = (((h as f32) * 0.02).round() as usize).max(4);

    let check_into = |step_diff: f32, mag: f32, thresh: f32| -> bool {
        if pol > 8.0 {
            step_diff >= 7.0 || (mag >= thresh && step_diff >= 3.0)
        } else if pol < -8.0 {
            step_diff <= -7.0 || (mag >= thresh && step_diff <= -3.0)
        } else {
            step_diff.abs() >= 7.0 || mag >= thresh
        }
    };

    let mut top_pts = Vec::new();
    let max_top_y = (((h as f32) * 0.55).round() as usize).min(h - pad_y - 2);
    for x in (pad_x..(w - pad_x)).step_by(2) {
        let mut best_y: Option<usize> = None;
        let mut best_score = 0.0f32;
        for y in (pad_y + 4)..max_top_y {
            let idx = y * w + x;
            let mag = f.horiz_edge_grad[idx];
            if mag < (top_t * 0.35).max(10.0) {
                continue;
            }
            if mag < f.horiz_edge_grad[(y - 1) * w + x] || mag < f.horiz_edge_grad[(y + 1) * w + x]
            {
                continue;
            }
            let out_l = (2..=5usize)
                .filter_map(|k| y.checked_sub(k).filter(|&ny| ny >= pad_y))
                .map(|ny| f.gray[ny * w + x] as f32)
                .fold((0.0f32, 0usize), |(s, c), v| (s + v, c + 1));
            let in_l = (2..=5usize)
                .map(|k| y + k)
                .filter(|&ny| ny < h - pad_y)
                .map(|ny| f.gray[ny * w + x] as f32)
                .fold((0.0f32, 0usize), |(s, c), v| (s + v, c + 1));
            let step = (if in_l.1 > 0 { in_l.0 / (in_l.1 as f32) } else { f.gray[idx] as f32 })
                - (if out_l.1 > 0 { out_l.0 / (out_l.1 as f32) } else { f.gray[idx] as f32 });
            if !check_into(step, mag, top_t) {
                continue;
            }
            let score = mag * (1.0 + (step.abs() / 14.0).min(2.5));
            if score > best_score {
                best_score = score;
                best_y = Some(y);
            }
        }
        if let Some(by) = best_y {
            top_pts.push(Pt2 {
                x: x as f32,
                y: by as f32,
            });
        }
    }

    let mut btm_pts = Vec::new();
    let min_btm_y = (((h as f32) * 0.45).round() as usize).max(pad_y + 2);
    for x in (pad_x..(w - pad_x)).step_by(2) {
        let mut best_y: Option<usize> = None;
        let mut best_score = 0.0f32;
        for y in (min_btm_y..(h - pad_y - 4)).rev() {
            let idx = y * w + x;
            let mag = f.horiz_edge_grad[idx];
            if mag < (top_t * 0.35).max(10.0) {
                continue;
            }
            if mag < f.horiz_edge_grad[(y - 1) * w + x] || mag < f.horiz_edge_grad[(y + 1) * w + x]
            {
                continue;
            }
            let out_l = (2..=5usize)
                .map(|k| y + k)
                .filter(|&ny| ny < h - pad_y)
                .map(|ny| f.gray[ny * w + x] as f32)
                .fold((0.0f32, 0usize), |(s, c), v| (s + v, c + 1));
            let in_l = (2..=5usize)
                .filter_map(|k| y.checked_sub(k).filter(|&ny| ny >= pad_y))
                .map(|ny| f.gray[ny * w + x] as f32)
                .fold((0.0f32, 0usize), |(s, c), v| (s + v, c + 1));
            let step = (if in_l.1 > 0 { in_l.0 / (in_l.1 as f32) } else { f.gray[idx] as f32 })
                - (if out_l.1 > 0 { out_l.0 / (out_l.1 as f32) } else { f.gray[idx] as f32 });
            if !check_into(step, mag, top_t) {
                continue;
            }
            let score = mag * (1.0 + (step.abs() / 14.0).min(2.5));
            if score > best_score {
                best_score = score;
                best_y = Some(y);
            }
        }
        if let Some(by) = best_y {
            btm_pts.push(Pt2 {
                x: x as f32,
                y: by as f32,
            });
        }
    }

    let mut left_pts = Vec::new();
    let max_left_x = (((w as f32) * 0.55).round() as usize).min(w - pad_x - 2);
    for y in (pad_y..(h - pad_y)).step_by(2) {
        let mut best_x: Option<usize> = None;
        let mut best_score = 0.0f32;
        for x in (pad_x + 4)..max_left_x {
            let idx = y * w + x;
            let mag = f.vert_edge_grad[idx];
            if mag < (left_t * 0.35).max(10.0) {
                continue;
            }
            if mag < f.vert_edge_grad[y * w + x - 1] || mag < f.vert_edge_grad[y * w + x + 1] {
                continue;
            }
            let out_l = (2..=5usize)
                .filter_map(|k| x.checked_sub(k).filter(|&nx| nx >= pad_x))
                .map(|nx| f.gray[y * w + nx] as f32)
                .fold((0.0f32, 0usize), |(s, c), v| (s + v, c + 1));
            let in_l = (2..=5usize)
                .map(|k| x + k)
                .filter(|&nx| nx < w - pad_x)
                .map(|nx| f.gray[y * w + nx] as f32)
                .fold((0.0f32, 0usize), |(s, c), v| (s + v, c + 1));
            let step = (if in_l.1 > 0 { in_l.0 / (in_l.1 as f32) } else { f.gray[idx] as f32 })
                - (if out_l.1 > 0 { out_l.0 / (out_l.1 as f32) } else { f.gray[idx] as f32 });
            if !check_into(step, mag, left_t) {
                continue;
            }
            let score = mag * (1.0 + (step.abs() / 14.0).min(2.5));
            if score > best_score {
                best_score = score;
                best_x = Some(x);
            }
        }
        if let Some(bx) = best_x {
            left_pts.push(Pt2 {
                x: bx as f32,
                y: y as f32,
            });
        }
    }

    let mut right_pts = Vec::new();
    let min_right_x = (((w as f32) * 0.45).round() as usize).max(pad_x + 2);
    for y in (pad_y..(h - pad_y)).step_by(2) {
        let mut best_x: Option<usize> = None;
        let mut best_score = 0.0f32;
        for x in (min_right_x..(w - pad_x - 4)).rev() {
            let idx = y * w + x;
            let mag = f.vert_edge_grad[idx];
            if mag < (left_t * 0.35).max(10.0) {
                continue;
            }
            if mag < f.vert_edge_grad[y * w + x - 1] || mag < f.vert_edge_grad[y * w + x + 1] {
                continue;
            }
            let out_l = (2..=5usize)
                .map(|k| x + k)
                .filter(|&nx| nx < w - pad_x)
                .map(|nx| f.gray[y * w + nx] as f32)
                .fold((0.0f32, 0usize), |(s, c), v| (s + v, c + 1));
            let in_l = (2..=5usize)
                .filter_map(|k| x.checked_sub(k).filter(|&nx| nx >= pad_x))
                .map(|nx| f.gray[y * w + nx] as f32)
                .fold((0.0f32, 0usize), |(s, c), v| (s + v, c + 1));
            let step = (if in_l.1 > 0 { in_l.0 / (in_l.1 as f32) } else { f.gray[idx] as f32 })
                - (if out_l.1 > 0 { out_l.0 / (out_l.1 as f32) } else { f.gray[idx] as f32 });
            if !check_into(step, mag, left_t) {
                continue;
            }
            let score = mag * (1.0 + (step.abs() / 14.0).min(2.5));
            if score > best_score {
                best_score = score;
                best_x = Some(x);
            }
        }
        if let Some(bx) = best_x {
            right_pts.push(Pt2 {
                x: bx as f32,
                y: y as f32,
            });
        }
    }

    let top_l = fit_line_ransac(&top_pts, true, 4.5, rng)?;
    let btm_l = fit_line_ransac(&btm_pts, true, 4.5, rng)?;
    let left_l = fit_line_ransac(&left_pts, false, 4.5, rng)?;
    let right_l = fit_line_ransac(&right_pts, false, 4.5, rng)?;
    quad_from_4_lines(top_l, right_l, btm_l, left_l)
}

fn score_quad(q: &[Pt2; 4], f: &EdgeField) -> f32 {
    let wf = f.w as f32;
    let hf = f.h as f32;
    for p in q {
        if p.x < -wf * 0.05 || p.x > wf * 1.05 || p.y < -hf * 0.05 || p.y > hf * 1.05 {
            return 0.0;
        }
    }
    let area = polygon_area(q);
    let area_ratio = area / (wf * hf).max(1.0);
    if !(0.05..=0.995).contains(&area_ratio) {
        return 0.0;
    }
    let ang_score = quad_angles_score(q);
    if ang_score <= 0.0 {
        return 0.0;
    }

    let mut edge_support = 0.0f32;
    let samples = 32usize;
    for e in 0..4 {
        let p1 = q[e];
        let p2 = q[(e + 1) % 4];
        let is_h = (p2.x - p1.x).abs() >= (p2.y - p1.y).abs();
        let field = if is_h {
            &f.horiz_edge_grad
        } else {
            &f.vert_edge_grad
        };
        let mag_ref = if is_h { f.horiz_mag_ref } else { f.vert_mag_ref };
        let mut hits = 0.0f32;
        for s in 1..=samples {
            let t = (s as f32) / ((samples + 1) as f32);
            let sx = ((p1.x + (p2.x - p1.x) * t).round() as isize).clamp(1, (f.w as isize) - 2)
                as usize;
            let sy = ((p1.y + (p2.y - p1.y) * t).round() as isize).clamp(1, (f.h as isize) - 2)
                as usize;
            let mut local_max = 0.0f32;
            for dy in -2isize..=2 {
                for dx in -2isize..=2 {
                    let nx = ((sx as isize) + dx).clamp(0, (f.w as isize) - 1) as usize;
                    let ny = ((sy as isize) + dy).clamp(0, (f.h as isize) - 1) as usize;
                    local_max = local_max.max(field[ny * f.w + nx]);
                }
            }
            hits += (local_max / mag_ref.max(12.0)).min(1.25);
        }
        edge_support += hits / (samples as f32);
    }
    let edge_norm = edge_support * 0.25;
    edge_norm * 0.72 + ang_score * 0.16 + area_ratio.sqrt() * 0.12
}

/// Detects the primary document quadrilateral (and optional 2-page spread split)
/// from an RGBA pixel buffer in 100% pure Rust.
pub fn detect_document_quad_rgba(rgba: &[u8], w: usize, h: usize) -> DetectedDocumentSpread {
    let fallback = ScanQuad {
        tl: Pt2 { x: 0.015, y: 0.015 },
        tr: Pt2 { x: 0.985, y: 0.015 },
        br: Pt2 { x: 0.985, y: 0.985 },
        bl: Pt2 { x: 0.015, y: 0.985 },
    };
    if w < 24 || h < 24 || rgba.len() < w * h * 4 {
        return DetectedDocumentSpread {
            full_quad: fallback,
            is_two_page: false,
            side_a_quad: None,
            side_b_quad: None,
        };
    }

    let field = EdgeField::from_rgba(rgba, w, h);
    let mut rng = Mulberry32::new();
    let mut best_q: Option<([Pt2; 4], f32)> = None;

    for frac in [0.55f32, 0.35, 0.20] {
        if let Some(q) = run_directional_inward_scan(&field, frac, &mut rng) {
            let s = score_quad(&q, &field);
            if best_q.map(|(_, bs)| s > bs).unwrap_or(true) && s > 0.08 {
                best_q = Some((q, s));
            }
        }
    }

    // Local background contrast hull fallback when inward RANSAC finds no valid quad
    if best_q.is_none() {
        let mut fg_pts = Vec::new();
        for y in (2..h - 2).step_by(2) {
            for x in (2..w - 2).step_by(2) {
                let idx = y * w + x;
                if ((field.gray[idx] as f32) - field.border_luma).abs() > 14.0
                    || (field.gray[idx] as f32) - field.blur_bg[idx] > 6.0
                {
                    fg_pts.push(Pt2 {
                        x: x as f32,
                        y: y as f32,
                    });
                }
            }
        }
        let hull = convex_hull(&fg_pts);
        if hull.len() >= 4 {
            let mut min_uv = f32::INFINITY;
            let mut max_uv = f32::NEG_INFINITY;
            let mut min_umv = f32::INFINITY;
            let mut max_umv = f32::NEG_INFINITY;
            let mut tl = hull[0];
            let mut br = hull[0];
            let mut tr = hull[0];
            let mut bl = hull[0];
            for &p in &hull {
                let s = p.x + p.y;
                let d = p.x - p.y;
                if s < min_uv {
                    min_uv = s;
                    tl = p;
                }
                if s > max_uv {
                    max_uv = s;
                    br = p;
                }
                if d > max_umv {
                    max_umv = d;
                    tr = p;
                }
                if d < min_umv {
                    min_umv = d;
                    bl = p;
                }
            }
            let q = order_quad_corners([tl, tr, br, bl]);
            let s = score_quad(&q, &field);
            if s > 0.10 {
                best_q = Some((q, s));
            }
        }
    }

    let Some((q, score)) = best_q else {
        return DetectedDocumentSpread {
            full_quad: fallback,
            is_two_page: false,
            side_a_quad: None,
            side_b_quad: None,
        };
    };

    let wf = w as f32;
    let hf = h as f32;
    let full_quad = ScanQuad {
        tl: Pt2 {
            x: (q[0].x / wf).clamp(0.0, 1.0),
            y: (q[0].y / hf).clamp(0.0, 1.0),
        },
        tr: Pt2 {
            x: (q[1].x / wf).clamp(0.0, 1.0),
            y: (q[1].y / hf).clamp(0.0, 1.0),
        },
        br: Pt2 {
            x: (q[2].x / wf).clamp(0.0, 1.0),
            y: (q[2].y / hf).clamp(0.0, 1.0),
        },
        bl: Pt2 {
            x: (q[3].x / wf).clamp(0.0, 1.0),
            y: (q[3].y / hf).clamp(0.0, 1.0),
        },
    };

    let qw = ((q[1].x - q[0].x).hypot(q[1].y - q[0].y)
        + (q[2].x - q[3].x).hypot(q[2].y - q[3].y))
        * 0.5;
    let qh = ((q[3].x - q[0].x).hypot(q[3].y - q[0].y)
        + (q[2].x - q[1].x).hypot(q[2].y - q[1].y))
        * 0.5;
    let is_two_page = score >= 0.65 && qw >= qh * 1.25;
    let (side_a_quad, side_b_quad) = if is_two_page {
        let mid_top = Pt2 {
            x: (full_quad.tl.x + full_quad.tr.x) * 0.5,
            y: (full_quad.tl.y + full_quad.tr.y) * 0.5,
        };
        let mid_btm = Pt2 {
            x: (full_quad.bl.x + full_quad.br.x) * 0.5,
            y: (full_quad.bl.y + full_quad.br.y) * 0.5,
        };
        (
            Some(ScanQuad {
                tl: full_quad.tl,
                tr: mid_top,
                br: mid_btm,
                bl: full_quad.bl,
            }),
            Some(ScanQuad {
                tl: mid_top,
                tr: full_quad.tr,
                br: full_quad.br,
                bl: mid_btm,
            }),
        )
    } else {
        (None, None)
    };

    DetectedDocumentSpread {
        full_quad,
        is_two_page,
        side_a_quad,
        side_b_quad,
    }
}

/// Pure-Rust port of `localEdgeSnapping.ts` (`prepareLocalEdges`, `snapPoint`, `snapEdge`)
/// for sub-pixel ridge-guided corner and mid-edge snapping during interactive perspective crop.
#[derive(Debug, Clone)]
pub struct LocalEdgeField {
    pub width: usize,
    pub height: usize,
    pub horizontal: Vec<f32>,
    pub vertical: Vec<f32>,
}

pub fn prepare_local_edges(rgba: &[u8], width: usize, height: usize) -> LocalEdgeField {
    let len = width * height;
    let mut horizontal = vec![0.0f32; len];
    let mut vertical = vec![0.0f32; len];
    if width <= 12 || height <= 12 || rgba.len() < len * 4 {
        return LocalEdgeField {
            width,
            height,
            horizontal,
            vertical,
        };
    }

    let response = |idx_byte: usize, stride: usize| -> f32 {
        let p2 = idx_byte + stride * 2;
        let m2 = idx_byte - stride * 2;
        let p4 = idx_byte + stride * 4;
        let m4 = idx_byte - stride * 4;
        let p6 = idx_byte + stride * 6;
        let m6 = idx_byte - stride * 6;
        let mut sharp = 0.0f32;
        let mut broad = 0.0f32;
        let mut polarity = 0.0f32;
        for c in 0..3 {
            let g = (rgba[p2 + c] as f32) - (rgba[m2 + c] as f32);
            let d = ((rgba[p6 + c] as f32) + (rgba[p4 + c] as f32)
                - (rgba[m6 + c] as f32)
                - (rgba[m4 + c] as f32))
                * 0.5;
            sharp += g * g;
            broad += d * d;
            polarity += g * d;
        }
        if polarity > 0.0 {
            (sharp / 3.0).sqrt().min((broad / 3.0).sqrt() * 1.25)
        } else {
            0.0
        }
    };

    let row_stride = width * 4;
    for y in 6..height - 6 {
        for x in 6..width - 6 {
            let i = y * width + x;
            horizontal[i] = response(i * 4, row_stride);
            vertical[i] = response(i * 4, 4);
        }
    }

    LocalEdgeField {
        width,
        height,
        horizontal,
        vertical,
    }
}

impl LocalEdgeField {
    fn read_response(&self, x: f32, y: f32, nx: f32, ny: f32) -> f32 {
        if self.width <= 12 || self.height <= 12 {
            return 0.0;
        }
        let fx = (x * (self.width as f32)).round() as isize;
        let fy = (y * (self.height as f32)).round() as isize;
        if fx < 6
            || fy < 6
            || fx >= (self.width as isize) - 6
            || fy >= (self.height as isize) - 6
        {
            return 0.0;
        }
        let i = (fy as usize) * self.width + (fx as usize);
        nx.abs() * self.vertical[i] + ny.abs() * self.horizontal[i]
    }

    /// Snaps normalized point `p` (`0..=1`) to the strongest supported ridge within `radius_px`.
    pub fn snap_point_to_ridge(
        &self,
        p: Pt2,
        display_w: f32,
        display_h: f32,
        radius_px: f32,
    ) -> Option<Pt2> {
        if self.width <= 12
            || self.height <= 12
            || display_w <= 1.0
            || display_h <= 1.0
            || radius_px <= 0.0
        {
            return None;
        }
        let fw = self.width as f32;
        let fh = self.height as f32;
        let rx = (radius_px * fw / display_w).ceil() as isize;
        let ry = (radius_px * fh / display_h).ceil() as isize;
        let min_y = ((p.y * fh).floor() as isize - ry).max(6) as usize;
        let max_y = ((p.y * fh).ceil() as isize + ry).min((self.height as isize) - 7) as usize;
        let min_x = ((p.x * fw).floor() as isize - rx).max(6) as usize;
        let max_x = ((p.x * fw).ceil() as isize + rx).min((self.width as isize) - 7) as usize;

        let mut best_score = 0.0f32;
        let mut best_target = None;

        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let dist = (((x as f32) / fw - p.x) * display_w)
                    .hypot(((y as f32) / fh - p.y) * display_h);
                if dist > radius_px {
                    continue;
                }
                let i = y * self.width + x;
                for is_horiz in [true, false] {
                    let values = if is_horiz {
                        &self.horizontal
                    } else {
                        &self.vertical
                    };
                    let normal = if is_horiz { self.width } else { 1 };
                    let v = values[i];
                    if v < 10.0 || v < values[i - normal] || v < values[i + normal] {
                        continue;
                    }
                    let along = if is_horiz { 1isize } else { self.width as isize };
                    let mut supported = 0usize;
                    for d in [-4isize, -2, 0, 2, 4] {
                        let j_signed = (i as isize) + d * along;
                        if j_signed >= (normal as isize)
                            && (j_signed as usize) + normal < values.len()
                        {
                            let j = j_signed as usize;
                            let peak = values[j - normal]
                                .max(values[j])
                                .max(values[j + normal]);
                            if peak >= 10.0 {
                                supported += 1;
                            }
                        }
                    }
                    if supported < 4 {
                        continue;
                    }
                    let score = v.min(100.0) * ((supported as f32) / 5.0)
                        / (1.0 + 3.0 * (dist / radius_px).powi(2));
                    if score > best_score {
                        best_score = score;
                        best_target = Some(Pt2 {
                            x: ((x as f32) / fw).clamp(0.0, 1.0),
                            y: ((y as f32) / fh).clamp(0.0, 1.0),
                        });
                    }
                }
            }
        }
        best_target
    }

    /// Snaps normalized edge `(a, b)` (`0..=1`) to a nearby parallel document boundary ridge.
    pub fn snap_edge_to_ridge(
        &self,
        a: Pt2,
        b: Pt2,
        display_w: f32,
        display_h: f32,
        radius_px: f32,
    ) -> Option<(Pt2, Pt2)> {
        let dx = (b.x - a.x) * display_w;
        let dy = (b.y - a.y) * display_h;
        let len = dx.hypot(dy);
        if len < 40.0 || display_w <= 1.0 || display_h <= 1.0 || radius_px <= 0.0 {
            return None;
        }
        let mx = (a.x + b.x) * 0.5;
        let my = (a.y + b.y) * 0.5;
        let max_off = radius_px.floor() as i32;
        let mut best_score = 0.0f32;
        let mut best_pair = None;

        for angle_deg in [-4.0f32, -2.0, 0.0, 2.0, 4.0] {
            let theta = angle_deg.to_radians();
            let ux = (dx * theta.cos() - dy * theta.sin()) / len;
            let uy = (dx * theta.sin() + dy * theta.cos()) / len;
            let nx = -uy;
            let ny = ux;
            for offset in -max_off..=max_off {
                let off = offset as f32;
                let pa = Pt2 {
                    x: mx + (nx * off - ux * len * 0.5) / display_w,
                    y: my + (ny * off - uy * len * 0.5) / display_h,
                };
                let pb = Pt2 {
                    x: mx + (nx * off + ux * len * 0.5) / display_w,
                    y: my + (ny * off + uy * len * 0.5) / display_h,
                };
                if pa.x < 0.0
                    || pa.x > 1.0
                    || pa.y < 0.0
                    || pa.y > 1.0
                    || pb.x < 0.0
                    || pb.x > 1.0
                    || pb.y < 0.0
                    || pb.y > 1.0
                {
                    continue;
                }
                let d_max = (((pa.x - a.x) * display_w).hypot((pa.y - a.y) * display_h))
                    .max(((pb.x - b.x) * display_w).hypot((pb.y - b.y) * display_h));
                if d_max > radius_px {
                    continue;
                }
                let mut supported = 0usize;
                let mut sum = 0.0f32;
                for s in 0..24 {
                    let t = 0.08 + 0.84 * (s as f32) / 23.0;
                    let sx = pa.x + (pb.x - pa.x) * t;
                    let sy = pa.y + (pb.y - pa.y) * t;
                    let resp = self
                        .read_response(sx, sy, nx, ny)
                        .max(self.read_response(sx + nx / display_w, sy + ny / display_h, nx, ny))
                        .max(self.read_response(sx - nx / display_w, sy - ny / display_h, nx, ny));
                    if resp >= 10.0 {
                        supported += 1;
                    }
                    sum += resp.min(100.0);
                }
                if supported < 15 {
                    continue;
                }
                let score = (sum / 24.0) * ((supported as f32) / 24.0)
                    / (1.0 + 1.5 * (d_max / radius_px).powi(2));
                if score > best_score {
                    best_score = score;
                    best_pair = Some((pa, pb));
                }
            }
        }
        best_pair
    }
}
