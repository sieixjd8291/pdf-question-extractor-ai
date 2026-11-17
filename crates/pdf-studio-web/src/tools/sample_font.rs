//! Pure-Rust Handwriting Sample-to-Font Pipeline & `SampleFontDialog`
//! (`SampleFontDialog.tsx`, `sampleFont.ts`, `glyphAlign.ts`, `glyphPriors.ts` + pure-Rust SFNT `.ttf` builder).

use crate::components::modal::Modal;
use crate::icons::{Icon, IconKind};
use crate::pdf_interop::{download_bytes, revoke_blob_url, revoke_blob_url_delayed};
use crate::storage::{get_gemini_api_key, GEMINI_KEY_HEADER};
use leptos::prelude::*;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

const DEFAULT_TEXT: &str = "The quick brown fox jumps over the lazy dog";
const BASIC_SET: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,?!'";
const ACCEPT_SAMPLE: &str = "image/png,image/jpeg,image/webp,image/svg+xml,.png,.jpg,.jpeg,.webp,.svg";

const MIN_COMPONENT_AREA: usize = 3;
const PAPER_CUTOFF: u8 = 205;
const UNITS_PER_EM: u16 = 1000;
const X_HEIGHT_UNITS: f64 = 500.0;
const CAP_HEIGHT_UNITS: f64 = 700.0;
const SIDE_BEARING: f64 = 40.0;

const X_HEIGHT_LETTERS: &str = "acemnorsuvwxz";
const CAP_HEIGHT_LETTERS: &str = "ABCDEFGHIKLMNOPRSTUVWXYZ0123456789bdfhklt";
const BASELINE_EXCLUDED: &str = "gjpqyQJ,;()[]{}|/@$_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InkComponent {
    pub x0: i32,
    pub x1: i32,
    pub y0: i32,
    pub y1: i32,
    pub area: usize,
}

#[derive(Debug, Clone)]
pub struct InkMap {
    pub width: usize,
    pub height: usize,
    /// 0 = paper, n > 0 = pixel belongs to `components[n - 1]`.
    pub labels: Vec<i32>,
    pub components: Vec<InkComponent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PiecePart {
    pub comp: i32,
    pub cut0: i32,
    pub cut1: i32,
    pub cut_y0: Option<i32>,
    pub cut_y1: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub parts: Vec<PiecePart>,
    pub x0: i32,
    pub x1: i32,
    pub y0: i32,
    pub y1: i32,
    pub area: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleRow {
    pub text: String,
    pub letters: Vec<String>,
    pub pieces: Vec<Piece>,
}

#[derive(Debug, Clone)]
pub struct Segmentation {
    pub rows: Vec<SampleRow>,
    pub error: Option<String>,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AiChar {
    pub c: String,
    pub box_norm: [f64; 4],
    pub sure: bool,
}

#[derive(Debug, Clone)]
pub struct AiLine {
    pub text: String,
    pub chars: Vec<AiChar>,
}

#[derive(Debug, Clone)]
pub struct BuiltFont {
    pub bytes: Vec<u8>,
    pub chars: Vec<String>,
}

pub fn row_matched(row: &SampleRow) -> bool {
    !row.letters.is_empty() && row.pieces.len() == row.letters.len()
}

pub fn letters_of(text: &str) -> Vec<String> {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_string())
        .collect()
}

fn median_f64(values: &[f64]) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    let mut s = values.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let m = s.len() >> 1;
    if s.len() % 2 == 1 {
        s[m]
    } else {
        (s[m - 1] + s[m]) * 0.5
    }
}

// ============================================================================
// 1. Otsu Binarization, Background Flattening, Grid Stripping & Ink Components
// ============================================================================

fn otsu_threshold(hist: &[u32; 256], total: usize) -> u8 {
    let mut sum: f64 = 0.0;
    for (i, &c) in hist.iter().enumerate() {
        sum += (i as f64) * (c as f64);
    }
    let mut sum_b = 0.0;
    let mut weight_b: usize = 0;
    let mut best = 0.0;
    let mut threshold: u8 = 128;
    for (t, &c) in hist.iter().enumerate() {
        weight_b += c as usize;
        if weight_b == 0 {
            continue;
        }
        let weight_f = total.saturating_sub(weight_b);
        if weight_f == 0 {
            break;
        }
        sum_b += (t as f64) * (c as f64);
        let mean_b = sum_b / (weight_b as f64);
        let mean_f = (sum - sum_b) / (weight_f as f64);
        let diff = mean_b - mean_f;
        let between = (weight_b as f64) * (weight_f as f64) * diff * diff;
        if between > best {
            best = between;
            threshold = t as u8;
        }
    }
    threshold.clamp(40, 220)
}

fn max_filter(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut tmp = vec![0.0f32; w * h];
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut m = 0.0f32;
            let x0 = x.saturating_sub(r);
            let x1 = (x + r).min(w - 1);
            for t in x0..=x1 {
                m = m.max(src[y * w + t]);
            }
            tmp[y * w + x] = m;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let mut m = 0.0f32;
            let y0 = y.saturating_sub(r);
            let y1 = (y + r).min(h - 1);
            for t in y0..=y1 {
                m = m.max(tmp[t * w + x]);
            }
            out[y * w + x] = m;
        }
    }
    out
}

fn flatten_background(gray: &mut [u8], w: usize, h: usize) {
    let longest = w.max(h);
    if longest < 64 {
        return;
    }
    let cell = ((longest as f64 / 150.0).round() as usize).max(4);
    let gw = w.div_ceil(cell);
    let gh = h.div_ceil(cell);
    let mut grid = vec![0.0f32; gw * gh];
    let mut hist = [0u16; 256];

    for gy in 0..gh {
        for gx in 0..gw {
            hist.fill(0);
            let mut count = 0usize;
            let y_end = ((gy + 1) * cell).min(h);
            let x_end = ((gx + 1) * cell).min(w);
            for y in (gy * cell)..y_end {
                for x in (gx * cell)..x_end {
                    hist[gray[y * w + x] as usize] += 1;
                    count += 1;
                }
            }
            let mut seen = 0usize;
            let mut v = 255usize;
            let target = ((count as f64) * 0.05).ceil() as usize;
            while v > 0 {
                seen += hist[v] as usize;
                if seen >= target.max(1) {
                    break;
                }
                v -= 1;
            }
            grid[gy * gw + gx] = v as f32;
        }
    }

    let mut sorted_cells = grid.clone();
    sorted_cells.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p90_idx = ((sorted_cells.len() as f64) * 0.9).floor() as usize;
    let floor = (sorted_cells[p90_idx.min(sorted_cells.len().saturating_sub(1))] * 0.4).max(16.0);

    let mut bg = max_filter(&grid, gw, gh, 3);
    for _ in 0..2 {
        let mut blurred = vec![0.0f32; gw * gh];
        for y in 0..gh {
            for x in 0..gw {
                let mut s = 0.0f32;
                let mut c = 0.0f32;
                for dy in -2i32..=2 {
                    let yy = y as i32 + dy;
                    if yy < 0 || yy >= gh as i32 {
                        continue;
                    }
                    for dx in -2i32..=2 {
                        let xx = x as i32 + dx;
                        if xx < 0 || xx >= gw as i32 {
                            continue;
                        }
                        s += bg[yy as usize * gw + xx as usize];
                        c += 1.0;
                    }
                }
                blurred[y * gw + x] = s / c.max(1.0);
            }
        }
        bg = blurred;
    }

    for y in 0..h {
        let fy = (((y as f32 + 0.5) / cell as f32) - 0.5).clamp(0.0, (gh.saturating_sub(1)) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(gh - 1);
        let ty = fy - y0 as f32;
        for x in 0..w {
            let fx = (((x as f32 + 0.5) / cell as f32) - 0.5).clamp(0.0, (gw.saturating_sub(1)) as f32);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(gw - 1);
            let tx = fx - x0 as f32;
            let top = bg[y0 * gw + x0] * (1.0 - tx) + bg[y0 * gw + x1] * tx;
            let bot = bg[y1 * gw + x0] * (1.0 - tx) + bg[y1 * gw + x1] * tx;
            let paper = (top * (1.0 - ty) + bot * ty).max(floor);
            let idx = y * w + x;
            gray[idx] = (((gray[idx] as f32 * 255.0) / paper).round() as i32).clamp(0, 255) as u8;
        }
    }
}

fn stroke_width(labels: &[i32], w: usize, h: usize) -> i32 {
    let mut runs = [0u32; 64];
    let mut total = 0u32;
    let mut y = 0usize;
    while y < h {
        let mut run = 0usize;
        for x in 0..=w {
            if x < w && labels[y * w + x] == -1 {
                run += 1;
                continue;
            }
            if run > 0 {
                runs[run.min(63)] += 1;
                total += 1;
                run = 0;
            }
        }
        y += 2;
    }
    if total == 0 {
        return 1;
    }
    let mut seen = 0u32;
    for (r, &cnt) in runs.iter().enumerate().skip(1) {
        seen += cnt;
        if seen * 2 >= total {
            return r as i32;
        }
    }
    63
}

fn strip_grid_lines(labels: &mut [i32], gray: &[u8], threshold: u8, w: usize, h: usize, pen: i32) {
    if w < 120 || h < 120 {
        return;
    }
    let horiz_max_thick = ((pen as f64 * 1.15).round() as i32).clamp(3, 5);
    let vert_max_thick = ((pen as f64 * 1.25).round() as i32).clamp(3, 6);
    let min_horiz_span = ((w as f64 * 0.42).round() as i32).max(80);
    let max_horiz_gap = ((w as f64 * 0.012).round() as i32).clamp(6, 12);
    let grid_cut = (threshold as i32 + 35).max(212).min(215) as u8;
    let mut drop = vec![0u8; w * h];
    let mut horiz_grid = vec![0u8; w * h];

    let is_line = |idx: usize, lbls: &[i32]| lbls[idx] == -1 || gray[idx] <= grid_cut;

    let vert_thick_at = |x: i32, y: i32, lbls: &[i32]| -> i32 {
        let mut y0 = y;
        while y0 > 0
            && is_line((y0 - 1) as usize * w + x as usize, lbls)
            && y - (y0 - 1) <= horiz_max_thick + 1
        {
            y0 -= 1;
        }
        let mut y1 = y;
        while y1 + 1 < h as i32
            && is_line((y1 + 1) as usize * w + x as usize, lbls)
            && (y1 + 1) - y <= horiz_max_thick + 1
        {
            y1 += 1;
        }
        y1 - y0 + 1
    };

    for y in 0..h as i32 {
        let mut run_start = -1i32;
        let mut last_ink_x = -1i32;
        let mut ink_cols = 0i32;
        let mut self_cols = 0i32;
        let mut thin_cols = 0i32;

        let flush_horiz = |end_x: i32,
                           run_start: &mut i32,
                           last_ink_x: &mut i32,
                           ink_cols: &mut i32,
                           self_cols: &mut i32,
                           thin_cols: &mut i32,
                           horiz_grid: &mut [u8],
                           drop: &mut [u8]| {
            let span = end_x - *run_start;
            if *run_start >= 0
                && span >= min_horiz_span
                && (*self_cols as f64) >= span as f64 * 0.62
                && (*ink_cols as f64) >= span as f64 * 0.76
                && (*thin_cols as f64) >= span as f64 * 0.68
            {
                for xx in *run_start..end_x {
                    for dy in -1..=1 {
                        let yy = y + dy;
                        if yy >= 0 && yy < h as i32 && is_line(yy as usize * w + xx as usize, labels) {
                            horiz_grid[yy as usize * w + xx as usize] = 1;
                        }
                    }
                    let idx = y as usize * w + xx as usize;
                    if labels[idx] == -1 && vert_thick_at(xx, y, labels) <= horiz_max_thick {
                        drop[idx] = 1;
                    } else if !is_line(idx, labels) {
                        for dy in [-1i32, 1] {
                            let yy = y + dy;
                            if yy >= 0 && yy < h as i32 {
                                let nidx = yy as usize * w + xx as usize;
                                if labels[nidx] == -1 && vert_thick_at(xx, yy, labels) <= horiz_max_thick {
                                    drop[nidx] = 1;
                                }
                            }
                        }
                    }
                }
            }
            *run_start = -1;
            *last_ink_x = -1;
            *ink_cols = 0;
            *self_cols = 0;
            *thin_cols = 0;
        };

        for x in 0..w as i32 {
            let mut has_near = false;
            let mut thin_near = false;
            let self_has = is_line(y as usize * w + x as usize, labels);
            for dy in -1..=1 {
                let yy = y + dy;
                if yy < 0 || yy >= h as i32 {
                    continue;
                }
                if is_line(yy as usize * w + x as usize, labels) {
                    has_near = true;
                    if vert_thick_at(x, yy, labels) <= horiz_max_thick {
                        thin_near = true;
                    }
                }
            }
            if has_near {
                if run_start < 0 {
                    run_start = x;
                }
                last_ink_x = x;
                ink_cols += 1;
                if self_has {
                    self_cols += 1;
                }
                if thin_near {
                    thin_cols += 1;
                }
            } else if run_start >= 0 && x - last_ink_x > max_horiz_gap {
                flush_horiz(
                    last_ink_x + 1,
                    &mut run_start,
                    &mut last_ink_x,
                    &mut ink_cols,
                    &mut self_cols,
                    &mut thin_cols,
                    &mut horiz_grid,
                    &mut drop,
                );
            }
        }
        if run_start >= 0 {
            flush_horiz(
                last_ink_x + 1,
                &mut run_start,
                &mut last_ink_x,
                &mut ink_cols,
                &mut self_cols,
                &mut thin_cols,
                &mut horiz_grid,
                &mut drop,
            );
        }
    }

    for i in 0..w * h {
        if drop[i] != 0 {
            labels[i] = 0;
        }
    }

    // Vertical cell dividers bridging between horizontal grid lines
    let vert_cut = (threshold as i32 + 25).max(195).min(212) as u8;
    let is_vert_line = |idx: usize, lbls: &[i32]| lbls[idx] == -1 || gray[idx] <= vert_cut;
    let horiz_thick_at = |x: i32, y: i32, lbls: &[i32]| -> i32 {
        let mut x0 = x;
        while x0 > 0
            && lbls[y as usize * w + (x0 - 1) as usize] == -1
            && x - (x0 - 1) <= vert_max_thick + 1
        {
            x0 -= 1;
        }
        let mut x1 = x;
        while x1 + 1 < w as i32
            && lbls[y as usize * w + (x1 + 1) as usize] == -1
            && (x1 + 1) - x <= vert_max_thick + 1
        {
            x1 += 1;
        }
        x1 - x0 + 1
    };
    let touches_horiz_near = |x: i32, y: i32| -> bool {
        for dy in -1..=1 {
            let yy = y + dy;
            if yy < 0 || yy >= h as i32 {
                continue;
            }
            for dx in -1..=1 {
                let xx = x + dx;
                if xx >= 0 && xx < w as i32 && horiz_grid[yy as usize * w + xx as usize] != 0 {
                    return true;
                }
            }
        }
        false
    };

    let min_vert_span = ((h as f64 * 0.035).round() as i32).max(22);
    for x in 0..w as i32 {
        let mut run_start = -1i32;
        let mut last_y = -1i32;
        let mut ink_rows = 0i32;
        let mut thin_rows = 0i32;
        for y in 0..=h as i32 {
            let has = if y < h as i32 {
                is_vert_line(y as usize * w + x as usize, labels)
            } else {
                false
            };
            if has {
                if run_start < 0 {
                    run_start = y;
                }
                last_y = y;
                ink_rows += 1;
                if horiz_thick_at(x, y, labels) <= vert_max_thick {
                    thin_rows += 1;
                }
            } else if run_start >= 0 && (y == h as i32 || y - last_y > 1) {
                let end_y = last_y + 1;
                let span = end_y - run_start;
                if span >= min_vert_span
                    && (ink_rows as f64) >= span as f64 * 0.85
                    && (thin_rows as f64) >= span as f64 * 0.78
                    && touches_horiz_near(x, run_start)
                    && touches_horiz_near(x, end_y - 1)
                {
                    for yy in run_start..end_y {
                        let idx = yy as usize * w + x as usize;
                        if labels[idx] == -1 && horiz_thick_at(x, yy, labels) <= vert_max_thick {
                            drop[idx] = 1;
                        }
                    }
                }
                run_start = -1;
                last_y = -1;
                ink_rows = 0;
                thin_rows = 0;
            }
        }
    }
    for i in 0..w * h {
        if drop[i] != 0 {
            labels[i] = 0;
        }
    }
}

fn is_hollow_frame(labels: &[i32], w: usize, comp: InkComponent, id: i32, pen: i32) -> bool {
    let bw = comp.x1 - comp.x0 + 1;
    let bh = comp.y1 - comp.y0 + 1;
    let min_side = 18.max(pen * 7);
    if bw < min_side || bh < min_side {
        return false;
    }
    if bw < 28.max(pen * 10) && bh < 28.max(pen * 10) {
        return false;
    }
    let border = ((pen as f64 * 2.2).round() as i32)
        .min(((bw.min(bh) as f64) * 0.2).floor() as i32)
        .max(3);
    let mut border_ink = 0usize;
    let mut inner_ink = 0usize;
    let mut top_seen = vec![0u8; bw as usize];
    let mut bot_seen = vec![0u8; bw as usize];
    let mut left_seen = vec![0u8; bh as usize];
    let mut right_seen = vec![0u8; bh as usize];
    let (mut top_cols, mut bot_cols, mut left_rows, mut right_rows) = (0i32, 0i32, 0i32, 0i32);

    for y in comp.y0..=comp.y1 {
        let on_top = y - comp.y0 < border;
        let on_bot = comp.y1 - y < border;
        for x in comp.x0..=comp.x1 {
            if labels[y as usize * w + x as usize] != id {
                continue;
            }
            let on_left = x - comp.x0 < border;
            let on_right = comp.x1 - x < border;
            if on_top || on_bot || on_left || on_right {
                border_ink += 1;
                let rx = (x - comp.x0) as usize;
                let ry = (y - comp.y0) as usize;
                if on_top && top_seen[rx] == 0 {
                    top_seen[rx] = 1;
                    top_cols += 1;
                }
                if on_bot && bot_seen[rx] == 0 {
                    bot_seen[rx] = 1;
                    bot_cols += 1;
                }
                if on_left && left_seen[ry] == 0 {
                    left_seen[ry] = 1;
                    left_rows += 1;
                }
                if on_right && right_seen[ry] == 0 {
                    right_seen[ry] = 1;
                    right_rows += 1;
                }
            } else {
                inner_ink += 1;
            }
        }
    }
    let total = border_ink + inner_ink;
    if total == 0 {
        return false;
    }
    let four_sides = top_cols as f64 >= bw as f64 * 0.75
        && bot_cols as f64 >= bw as f64 * 0.75
        && left_rows as f64 >= bh as f64 * 0.75
        && right_rows as f64 >= bh as f64 * 0.75;
    if four_sides
        && (inner_ink as f64) <= total as f64 * 0.12
        && ((bw > 44.max((w as f64 * 0.045) as i32) && bh > 44.max(pen * 14))
            || bw > pen * 24
            || bh > pen * 24)
    {
        return true;
    }
    if bw as f64 > w as f64 * 0.35
        && bh > pen * 6
        && (inner_ink as f64) <= total as f64 * 0.25
        && (top_cols as f64 >= bw as f64 * 0.7 || bot_cols as f64 >= bw as f64 * 0.7)
    {
        return true;
    }
    false
}

pub fn build_ink_map(rgba: &[u8], w: usize, h: usize) -> InkMap {
    let n = w * h;
    let mut gray = vec![255u8; n];
    let mut chroma = vec![0u8; n];
    let mut hue_bin = vec![0u8; n];

    for i in 0..n {
        let a = rgba[i * 4 + 3] as f64 / 255.0;
        let r = rgba[i * 4] as f64 * a + 255.0 * (1.0 - a);
        let g = rgba[i * 4 + 1] as f64 * a + 255.0 * (1.0 - a);
        let b = rgba[i * 4 + 2] as f64 * a + 255.0 * (1.0 - a);
        gray[i] = (r * 0.299 + g * 0.587 + b * 0.114).clamp(0.0, 255.0) as u8;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let c = max_c - min_c;
        chroma[i] = if max_c > 0.0 {
            (((c * 255.0) / max_c.max(128.0)).round() as i32).clamp(0, 255) as u8
        } else {
            0
        };
        if c > 0.0 {
            let hue = if (max_c - r).abs() < 1e-6 {
                ((g - b) / c + 6.0) % 6.0
            } else if (max_c - g).abs() < 1e-6 {
                (b - r) / c + 2.0
            } else {
                (r - g) / c + 4.0
            };
            hue_bin[i] = ((hue * 6.0) as i32).clamp(0, 35) as u8;
        }
    }

    flatten_background(&mut gray, w, h);
    let mut hist = [0u32; 256];
    for &gv in &gray {
        hist[gv as usize] += 1;
    }
    let mut threshold = PAPER_CUTOFF.min(otsu_threshold(&hist, n));

    const COLORED: u8 = 65;
    let mut dark = 0usize;
    let mut colored = 0usize;
    let mut hue_count = [0u32; 36];
    for i in 0..n {
        if gray[i] > threshold {
            continue;
        }
        dark += 1;
        if chroma[i] >= COLORED {
            colored += 1;
            hue_count[hue_bin[i] as usize] += 1;
        }
    }
    if colored > 0 {
        let colored_pen = (colored as f64) > (dark as f64) * 0.5;
        let pen_hue = hue_count
            .iter()
            .enumerate()
            .max_by_key(|(_, &c)| c)
            .map(|(idx, _)| idx as i32)
            .unwrap_or(0);
        let off_hue = |bin: u8| -> bool {
            let diff = (bin as i32 - pen_hue).abs();
            diff.min(36 - diff) > 3
        };
        hist = [0u32; 256];
        for i in 0..n {
            if chroma[i] >= COLORED && (!colored_pen || off_hue(hue_bin[i])) {
                gray[i] = 255;
            }
            hist[gray[i] as usize] += 1;
        }
        threshold = PAPER_CUTOFF.min(otsu_threshold(&hist, n));
    }

    let mut labels = vec![0i32; n];
    for i in 0..n {
        if gray[i] <= threshold {
            labels[i] = -1;
        }
    }
    let pen = stroke_width(&labels, w, h);
    strip_grid_lines(&mut labels, &gray, threshold, w, h, pen);

    let mut found: Vec<InkComponent> = Vec::new();
    let mut stack = Vec::with_capacity(1024);
    for start in 0..n {
        if labels[start] != -1 {
            continue;
        }
        let id = (found.len() + 1) as i32;
        let mut comp = InkComponent {
            x0: w as i32,
            x1: 0,
            y0: h as i32,
            y1: 0,
            area: 0,
        };
        stack.clear();
        stack.push(start);
        labels[start] = id;
        while let Some(p) = stack.pop() {
            let x = (p % w) as i32;
            let y = (p / w) as i32;
            comp.area += 1;
            comp.x0 = comp.x0.min(x);
            comp.x1 = comp.x1.max(x);
            comp.y0 = comp.y0.min(y);
            comp.y1 = comp.y1.max(y);
            for dy in -1i32..=1 {
                let ny = y + dy;
                if ny < 0 || ny >= h as i32 {
                    continue;
                }
                for dx in -1i32..=1 {
                    let nx = x + dx;
                    if nx < 0 || nx >= w as i32 {
                        continue;
                    }
                    let q = ny as usize * w + nx as usize;
                    if labels[q] == -1 {
                        labels[q] = id;
                        stack.push(q);
                    }
                }
            }
        }
        found.push(comp);
    }

    let max_dim = w.max(h) as f64 / 100.0;
    let min_area = MIN_COMPONENT_AREA.max(((pen as f64 * pen as f64 * 0.5).min(max_dim * max_dim)).round() as usize);
    let mut keep = vec![0i32; found.len() + 1];
    let mut components = Vec::new();
    for (i, &c) in found.iter().enumerate() {
        let id = (i + 1) as i32;
        let bw = (c.x1 - c.x0 + 1) as usize;
        let bh = (c.y1 - c.y0 + 1) as usize;
        let touches_edge = c.x0 == 0 || c.y0 == 0 || c.x1 == w as i32 - 1 || c.y1 == h as i32 - 1;
        let solid = c.area as f64 > (bw * bh) as f64 * 0.5 && bw as i32 > pen * 12 && bh as i32 > pen * 12;
        let edge_blob = touches_edge
            && (bw as f64 > w as f64 * 0.3 || bh as f64 > h as f64 * 0.3)
            && c.area as f64 > (bw * bh) as f64 * 0.35;
        if c.area < min_area || solid || edge_blob || is_hollow_frame(&labels, w, c, id, pen) {
            continue;
        }
        components.push(c);
        keep[id as usize] = components.len() as i32;
    }
    if components.len() != found.len() {
        for l in &mut labels {
            if *l > 0 {
                *l = keep[*l as usize];
            }
        }
    }

    InkMap {
        width: w,
        height: h,
        labels,
        components,
    }
}

// ============================================================================
// 2. Pieces, Line Bands, Atom Clustering & DP Glyph Alignment
// ============================================================================

fn measure_piece(ink: &InkMap, parts: Vec<PiecePart>) -> Piece {
    let (mut x0, mut x1, mut y0, mut y1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
    let mut area = 0usize;
    for part in &parts {
        if part.comp <= 0 || (part.comp as usize) > ink.components.len() {
            continue;
        }
        let c = ink.components[part.comp as usize - 1];
        let from_x = c.x0.max(part.cut0);
        let to_x = c.x1.min(part.cut1.saturating_sub(1));
        let from_y = c.y0.max(part.cut_y0.unwrap_or(i32::MIN));
        let to_y = c.y1.min(part.cut_y1.map(|v| v - 1).unwrap_or(i32::MAX));
        if from_x > to_x || from_y > to_y {
            continue;
        }
        for y in from_y..=to_y {
            let row = y as usize * ink.width;
            for x in from_x..=to_x {
                if ink.labels[row + x as usize] != part.comp {
                    continue;
                }
                area += 1;
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    if area == 0 {
        Piece { parts, x0: 0, x1: 0, y0: 0, y1: 0, area: 0 }
    } else {
        Piece { parts, x0, x1, y0, y1, area }
    }
}

fn column_ink(ink: &InkMap, piece: &Piece) -> Vec<u32> {
    let width = (piece.x1 - piece.x0 + 1).max(1) as usize;
    let mut cols = vec![0u32; width];
    for part in &piece.parts {
        let c = ink.components[part.comp as usize - 1];
        let from_x = c.x0.max(part.cut0).max(piece.x0);
        let to_x = c.x1.min(part.cut1.saturating_sub(1)).min(piece.x1);
        let from_y = c.y0.max(part.cut_y0.unwrap_or(i32::MIN)).max(piece.y0);
        let to_y = c.y1.min(part.cut_y1.map(|v| v - 1).unwrap_or(i32::MAX)).min(piece.y1);
        if from_x > to_x || from_y > to_y {
            continue;
        }
        for y in from_y..=to_y {
            let row = y as usize * ink.width;
            for x in from_x..=to_x {
                if ink.labels[row + x as usize] == part.comp {
                    cols[(x - piece.x0) as usize] += 1;
                }
            }
        }
    }
    cols
}

pub fn merge_pieces(ink: &InkMap, a: &Piece, b: &Piece) -> Piece {
    let mut parts = a.parts.clone();
    parts.extend(b.parts.iter().copied());
    measure_piece(ink, parts)
}

fn thinnest_column(cols: &[u32], from: usize, to: usize, target: f64) -> usize {
    let peak = (*cols.iter().max().unwrap_or(&1)).max(1) as f64;
    let mut best = (target.round() as usize).clamp(1, cols.len().saturating_sub(1));
    let mut best_score = f64::INFINITY;
    let span = (to.saturating_sub(from)).max(1) as f64;
    let start = from.max(1);
    let end = to.min(cols.len().saturating_sub(2));
    if start <= end {
        for (i, &cv) in cols.iter().enumerate().take(end + 1).skip(start) {
            let score = (cv as f64) / peak + ((i as f64 - target).abs() / span) * 0.35;
            if score < best_score {
                best_score = score;
                best = i;
            }
        }
    }
    best
}

fn cut_piece(ink: &InkMap, piece: &Piece, cut: i32) -> Option<(Piece, Piece)> {
    let mut left = Vec::new();
    let mut right = Vec::new();
    for p in &piece.parts {
        if p.cut0 < cut {
            left.push(PiecePart {
                comp: p.comp,
                cut0: p.cut0,
                cut1: p.cut1.min(cut),
                cut_y0: p.cut_y0,
                cut_y1: p.cut_y1,
            });
        }
        if p.cut1 > cut {
            right.push(PiecePart {
                comp: p.comp,
                cut0: p.cut0.max(cut),
                cut1: p.cut1,
                cut_y0: p.cut_y0,
                cut_y1: p.cut_y1,
            });
        }
    }
    let a = measure_piece(ink, left);
    let b = measure_piece(ink, right);
    if a.area == 0 || b.area == 0 {
        None
    } else {
        Some((a, b))
    }
}

pub fn split_piece(ink: &InkMap, piece: &Piece) -> Option<[Piece; 2]> {
    let width = (piece.x1 - piece.x0 + 1) as usize;
    if width < 4 {
        return None;
    }
    let cols = column_ink(ink, piece);
    let best_col = thinnest_column(
        &cols,
        (width as f64 * 0.25).floor() as usize,
        (width as f64 * 0.75).ceil() as usize,
        width as f64 * 0.5,
    );
    cut_piece(ink, piece, piece.x0 + best_col as i32).map(|(a, b)| [a, b])
}

#[derive(Debug, Clone, Copy)]
struct Band {
    y0: i32,
    y1: i32,
}

fn ink_gap(ink: &InkMap, id_a: i32, id_b: i32) -> i32 {
    let a = ink.components[id_a as usize - 1];
    let b = ink.components[id_b as usize - 1];
    let from = a.x0.max(b.x0);
    let to = a.x1.min(b.x1);
    let extent = |id: i32, c: InkComponent| -> Option<(i32, i32)> {
        if from > to {
            return None;
        }
        let mut top = i32::MAX;
        let mut bot = i32::MIN;
        for y in c.y0..=c.y1 {
            for x in from..=to {
                if ink.labels[y as usize * ink.width + x as usize] == id {
                    top = top.min(y);
                    bot = y;
                    break;
                }
            }
        }
        if top == i32::MAX {
            None
        } else {
            Some((top, bot))
        }
    };
    match (extent(id_a, a), extent(id_b, b)) {
        (Some((ta, ba)), Some((tb, bb))) => 0.max(tb - ba - 1).max(ta - bb - 1),
        _ => 0.max(b.y0 - a.y1).max(a.y0 - b.y1),
    }
}

fn attach_marks(ink: &InkMap, pieces: Vec<Piece>, text: &str) -> Vec<Piece> {
    if pieces.len() < 2 {
        return pieces;
    }
    let areas: Vec<f64> = pieces.iter().map(|p| p.area as f64).collect();
    let area_med = median_f64(&areas);
    let widths: Vec<f64> = pieces.iter().map(|p| (p.x1 - p.x0 + 1) as f64).collect();
    let width_med = median_f64(&widths).max(1.0);
    let letter_heights: Vec<f64> = pieces
        .iter()
        .filter(|p| p.area as f64 >= area_med * 0.25)
        .map(|p| (p.y1 - p.y0 + 1) as f64)
        .collect();
    let stack_gap = 0.45 * median_f64(if letter_heights.is_empty() { &widths } else { &letter_heights }).max(1.0);
    let has_high_marks = text.chars().any(|c| matches!(c, '\'' | '"' | '`' | '^' | '*' | '°' | '‘' | '’' | '“' | '”'));
    let max_gap = if has_high_marks { 0.0 } else { width_med * 0.35 };

    let mut out = pieces;
    let mut i = 0usize;
    while i < out.len() {
        if (out[i].area as f64) >= area_med * 0.25 {
            i += 1;
            continue;
        }
        let p = out[i].clone();
        let mut best: Option<usize> = None;
        let mut best_gap = f64::INFINITY;
        for (j, q) in out.iter().enumerate() {
            if j == i || (q.area as f64) < (p.area as f64) * 1.8 {
                continue;
            }
            let qh = (q.y1 - q.y0 + 1) as f64;
            let is_top_mark = (p.y1 as f64) <= q.y0 as f64 + qh * 0.35;
            let gap = 0.max(p.x0.max(q.x0) - p.x1.min(q.x1)) as f64;
            let min_ink_dist = p
                .parts
                .iter()
                .flat_map(|pp| q.parts.iter().map(|qp| ink_gap(ink, pp.comp, qp.comp)))
                .min()
                .unwrap_or(999) as f64;
            if is_top_mark {
                if (q.y0 - p.y1) as f64 > stack_gap || min_ink_dist > stack_gap || gap > max_gap {
                    continue;
                }
            } else {
                let combined_w = (p.x1.max(q.x1) - p.x0.min(q.x0) + 1) as f64;
                let inside_box = p.y0 >= q.y0 - 2 && p.y1 <= q.y1 + 3 && gap <= 3.0 && combined_w <= width_med * 1.55;
                if !inside_box && (gap > 2.0 || min_ink_dist > 4.0 || p.y0 > q.y1 + 3) {
                    continue;
                }
            }
            let pw = (p.x1 - p.x0 + 1).max(1) as f64;
            let qw = (q.x1 - q.x0 + 1).max(1) as f64;
            let overlap = 0.max(p.x1.min(q.x1) - p.x0.max(q.x0) + 1) as f64 / pw;
            let center_dist = ((p.x0 + p.x1) as f64 * 0.5 - (q.x0 + q.x1) as f64 * 0.5).abs() / (qw * 4.0)
                + if is_top_mark {
                    ((p.y1 - q.y0) as f64 / qh).max(0.0) * 2.0
                } else {
                    0.0
                };
            let score = gap - overlap + center_dist;
            if score < best_gap {
                best_gap = score;
                best = Some(j);
            }
        }
        if let Some(target) = best {
            let merged = merge_pieces(ink, &out[target], &p);
            out[target] = merged;
            out.remove(i);
            i = 0;
        } else {
            i += 1;
        }
    }
    out.sort_by_key(|p| p.x0);
    out
}

fn cluster_row(
    ink: &InkMap,
    comp_ids: &[i32],
    text: &str,
    split_side_by_side: bool,
    band: Option<Band>,
    shared_ids: &HashSet<i32>,
) -> Vec<Piece> {
    #[derive(Clone, Copy)]
    struct Item {
        id: i32,
        clip: bool,
        c: InkComponent,
    }
    let mut comps: Vec<Item> = comp_ids
        .iter()
        .filter_map(|&id| {
            let raw = ink.components[id as usize - 1];
            let clip = band.is_some() && shared_ids.contains(&id);
            let y0 = if let (true, Some(b)) = (clip, band) { raw.y0.max(b.y0) } else { raw.y0 };
            let y1 = if let (true, Some(b)) = (clip, band) { raw.y1.min(b.y1) } else { raw.y1 };
            (y1 >= y0).then_some(Item {
                id,
                clip,
                c: InkComponent { y0, y1, ..raw },
            })
        })
        .collect();
    comps.sort_by_key(|p| p.c.x0);
    if comps.is_empty() {
        return Vec::new();
    }

    let areas: Vec<f64> = comps.iter().map(|p| p.c.area as f64).collect();
    let area_med = median_f64(&areas);
    let letter_hs: Vec<f64> = comps
        .iter()
        .filter(|p| p.c.area as f64 >= area_med * 0.25)
        .map(|p| (p.c.y1 - p.c.y0 + 1) as f64)
        .collect();
    let all_hs: Vec<f64> = comps.iter().map(|p| (p.c.y1 - p.c.y0 + 1) as f64).collect();
    let all_ws: Vec<f64> = comps.iter().map(|p| (p.c.x1 - p.c.x0 + 1) as f64).collect();
    let med_h = median_f64(&all_hs).max(1.0);
    let med_w = median_f64(&all_ws).max(1.0);
    let stack_gap = 0.45 * median_f64(if letter_hs.is_empty() { &all_hs } else { &letter_hs }).max(1.0);

    let mut parent: Vec<usize> = (0..comps.len()).collect();
    fn find(parent: &mut [usize], i: usize) -> usize {
        if parent[i] == i {
            i
        } else {
            let r = find(parent, parent[i]);
            parent[i] = r;
            r
        }
    }

    for i in 0..comps.len() {
        let a = comps[i].c;
        let aw = (a.x1 - a.x0 + 1) as f64;
        let ah = (a.y1 - a.y0 + 1) as f64;
        for j in (i + 1)..comps.len() {
            let b = comps[j].c;
            if b.x0 > a.x1 + 3 {
                break;
            }
            let bw = (b.x1 - b.x0 + 1) as f64;
            let bh = (b.y1 - b.y0 + 1) as f64;
            let overlap = (a.x1.min(b.x1) - a.x0.max(b.x0) + 1) as f64;
            let narrower = aw.min(bw);
            let wider = aw.max(bw);
            let combined_w = (a.x1.max(b.x1) - a.x0.min(b.x0) + 1) as f64;
            let v_overlap = (a.y1.min(b.y1) - a.y0.max(b.y0) + 1) as f64;
            let shorter = ah.min(bh);
            let taller = ah.max(bh);
            let combined_h = (a.y1.max(b.y1) - a.y0.min(b.y0) + 1) as f64;

            if overlap <= 0.0 {
                let h_gap = b.x0 - a.x1 - 1;
                let stem_and_bowl = split_side_by_side
                    && h_gap <= 2
                    && v_overlap >= shorter * 0.75
                    && narrower <= (med_w * 0.32).max(5.0)
                    && wider >= med_w * 0.45
                    && taller >= med_h * 0.85
                    && combined_w <= med_w * 1.15;
                if stem_and_bowl {
                    let ri = find(&mut parent, i);
                    let rj = find(&mut parent, j);
                    parent[rj] = ri;
                }
                continue;
            }
            if v_overlap < shorter * 0.25 && ah >= med_h * 0.6 && bh >= med_h * 0.6 && combined_h > med_h * 1.45 {
                continue;
            }
            if -v_overlap > stack_gap
                || (v_overlap <= 0.0 && ink_gap(ink, comps[i].id, comps[j].id) as f64 > stack_gap)
            {
                continue;
            }
            let same_glyph = overlap >= wider * 0.6
                && combined_w <= med_w * 1.35
                && ink_gap(ink, comps[i].id, comps[j].id) <= 3;
            if overlap > narrower * 0.5 && (!split_side_by_side || v_overlap < shorter * 0.4 || same_glyph) {
                let ri = find(&mut parent, i);
                let rj = find(&mut parent, j);
                parent[rj] = ri;
            }
        }
    }

    let mut groups: BTreeMap<usize, Vec<PiecePart>> = BTreeMap::new();
    for (idx, p) in comps.iter().enumerate() {
        let root = find(&mut parent, idx);
        groups.entry(root).or_default().push(PiecePart {
            comp: p.id,
            cut0: i32::MIN / 2,
            cut1: i32::MAX / 2,
            cut_y0: if p.clip { band.map(|b| b.y0) } else { None },
            cut_y1: if p.clip { band.map(|b| b.y1 + 1) } else { None },
        });
    }

    let mut pieces: Vec<Piece> = groups
        .into_values()
        .map(|parts| measure_piece(ink, parts))
        .filter(|p| p.area > 0)
        .collect();
    pieces.sort_by_key(|p| p.x0);
    attach_marks(ink, pieces, text)
}

fn split_band(ink: &InkMap, is_ink: &[u8], band: Band, density: &[f64], centroid: &[f64]) -> Vec<Band> {
    let h = band.y1 - band.y0 + 1;
    if h < 12 {
        return vec![band];
    }
    let mut peak = 0.0f64;
    for y in band.y0..=band.y1 {
        peak = peak.max(density[y as usize]);
    }
    let margin = ((h as f64 * 0.12).round() as i32).max(3);
    let mut candidates: Vec<i32> = Vec::new();
    for y in (band.y0 + margin)..=(band.y1 - margin) {
        let v = density[y as usize];
        if v > peak * 0.45 || v > density[(y - 1) as usize] || v > density[(y + 1) as usize] {
            continue;
        }
        let mut above = 0.0f64;
        let mut below = 0.0f64;
        for t in band.y0..y {
            above = above.max(density[t as usize]);
        }
        for t in (y + 1)..=band.y1 {
            below = below.max(density[t as usize]);
        }
        if v <= above.min(below) * 0.52 {
            candidates.push(y);
        }
    }
    candidates.sort_by(|&a, &b| {
        density[a as usize]
            .partial_cmp(&density[b as usize])
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for &cut in candidates.iter().take(10) {
        let mut above: HashMap<i32, usize> = HashMap::new();
        let mut below: HashMap<i32, usize> = HashMap::new();
        for y in band.y0..=band.y1 {
            let side = if y < cut { &mut above } else { &mut below };
            for x in 0..ink.width {
                let id = ink.labels[y as usize * ink.width + x];
                if id > 0 && is_ink[id as usize] != 0 {
                    *side.entry(id).or_insert(0) += 1;
                }
            }
        }
        let mut all_ids: HashSet<i32> = above.keys().copied().collect();
        all_ids.extend(below.keys().copied());
        let (mut total, mut mixed, mut top_mass, mut bot_mass) = (0usize, 0usize, 0usize, 0usize);
        for &id in &all_ids {
            let a = *above.get(&id).unwrap_or(&0);
            let b = *below.get(&id).unwrap_or(&0);
            total += a + b;
            let share = a as f64 / (a + b).max(1) as f64;
            if share >= 0.78 {
                top_mass += a + b;
            } else if share <= 0.22 {
                bot_mass += a + b;
            } else {
                mixed += a + b;
            }
        }
        let has_row = |lo: i32, hi: i32| -> bool {
            all_ids
                .iter()
                .filter(|&&id| centroid[id as usize] >= lo as f64 && centroid[id as usize] <= hi as f64)
                .count()
                >= 2
        };
        let min_side = (total as f64 * 0.14).min((total as f64 * 0.05).max(24.0));
        if (mixed as f64) <= total as f64 * 0.24
            && (mixed as f64) <= (top_mass.min(bot_mass) as f64) * 0.7
            && top_mass as f64 >= min_side
            && bot_mass as f64 >= min_side
            && has_row(band.y0, cut - 1)
            && has_row(cut, band.y1)
        {
            let mut out = split_band(ink, is_ink, Band { y0: band.y0, y1: cut - 1 }, density, centroid);
            out.extend(split_band(ink, is_ink, Band { y0: cut, y1: band.y1 }, density, centroid));
            return out;
        }
    }
    vec![band]
}

fn fold_mark_bands(bands: Vec<Band>, raw: &[f64], typed_lines: usize) -> Vec<Band> {
    if bands.len() < 2 {
        return bands;
    }
    let height = |b: Band| (b.y1 - b.y0 + 1) as f64;
    let ink_of = |b: Band| -> f64 { (b.y0..=b.y1).map(|y| raw[y as usize]).sum() };
    let max_ink = bands.iter().copied().map(ink_of).fold(0.0f64, f64::max);
    let main_lines: Vec<Band> = bands.iter().copied().filter(|&b| ink_of(b) >= max_ink * 0.2).collect();
    let lh_vec: Vec<f64> = main_lines.iter().copied().map(height).collect();
    let li_vec: Vec<f64> = main_lines.iter().copied().map(ink_of).collect();
    let line_height = median_f64(&lh_vec).max(1.0);
    let line_ink = median_f64(&li_vec).max(1.0);

    let mut out = bands;
    loop {
        let mut pick: Option<usize> = None;
        for (i, &b) in out.iter().enumerate() {
            let tiny = height(b) < line_height * 0.35 && ink_of(b) < line_ink * 0.06;
            let mark = height(b) < line_height * 0.5 && ink_of(b) < line_ink * 0.25;
            if !tiny && !(out.len() > typed_lines && mark) {
                continue;
            }
            if pick.map(|p| ink_of(b) < ink_of(out[p])).unwrap_or(true) {
                pick = Some(i);
            }
        }
        let Some(p) = pick else { break };
        if out.len() < 2 {
            break;
        }
        let above = if p > 0 { (out[p].y0 - out[p - 1].y1) as f64 } else { f64::INFINITY };
        let below = if p + 1 < out.len() { (out[p + 1].y0 - out[p].y1) as f64 } else { f64::INFINITY };
        let lo = p.min(if above <= below { p.saturating_sub(1) } else { p + 1 });
        let merged = Band {
            y0: out[lo].y0,
            y1: out[lo + 1].y1,
        };
        out.splice(lo..=(lo + 1), [merged]);
    }
    out
}

fn ink_rows(ink: &InkMap, text: &str) -> Option<Vec<Vec<Piece>>> {
    let valid: Vec<i32> = ink
        .components
        .iter()
        .enumerate()
        .filter_map(|(i, c)| (c.area >= MIN_COMPONENT_AREA).then_some((i + 1) as i32))
        .collect();
    if valid.is_empty() {
        return None;
    }

    let mut centroid = vec![0.0f64; ink.components.len() + 1];
    for &id in &valid {
        let c = ink.components[id as usize - 1];
        let mut sum = 0.0f64;
        let mut n = 0usize;
        for y in c.y0..=c.y1 {
            for x in c.x0..=c.x1 {
                if ink.labels[y as usize * ink.width + x as usize] == id {
                    sum += y as f64;
                    n += 1;
                }
            }
        }
        centroid[id as usize] = if n > 0 { sum / n as f64 } else { (c.y0 + c.y1) as f64 * 0.5 };
    }

    let typed_lines = text.lines().filter(|l| !l.trim().is_empty()).count().max(1);
    let mut is_ink = vec![0u8; ink.components.len() + 1];
    for &id in &valid {
        is_ink[id as usize] = 1;
    }
    let mut raw = vec![0.0f64; ink.height];
    for (y, slot) in raw.iter_mut().enumerate() {
        let mut cnt = 0usize;
        for x in 0..ink.width {
            let id = ink.labels[y * ink.width + x];
            if id > 0 && is_ink[id as usize] != 0 {
                cnt += 1;
            }
        }
        *slot = cnt as f64;
    }
    let heights: Vec<f64> = valid
        .iter()
        .map(|&id| {
            let c = ink.components[id as usize - 1];
            (c.y1 - c.y0 + 1) as f64
        })
        .collect();
    let win = ((median_f64(&heights) / 10.0).round() as i32).max(1);
    let mut density = vec![0.0f64; ink.height];
    for y in 0..ink.height {
        let mut s = 0.0f64;
        let mut cnt = 0usize;
        let t0 = (y as i32 - win).max(0) as usize;
        let t1 = (y as i32 + win).min(ink.height as i32 - 1) as usize;
        for &rv in raw.iter().take(t1 + 1).skip(t0) {
            s += rv;
            cnt += 1;
        }
        density[y] = s / cnt.max(1) as f64;
    }

    let mut spans = Vec::new();
    let mut y = 0usize;
    while y < ink.height {
        if raw[y] <= 0.0 {
            y += 1;
            continue;
        }
        let y0 = y as i32;
        while y < ink.height && raw[y] > 0.0 {
            y += 1;
        }
        spans.push(Band { y0, y1: y as i32 - 1 });
    }
    let split_bands: Vec<Band> = spans
        .into_iter()
        .flat_map(|b| split_band(ink, &is_ink, b, &density, &centroid))
        .collect();
    let bands = fold_mark_bands(split_bands, &raw, typed_lines);
    if bands.is_empty() {
        return None;
    }

    let med_comp_h = median_f64(&heights).max(1.0);
    let mut buckets: Vec<Vec<i32>> = vec![Vec::new(); bands.len()];
    for &id in &valid {
        let c = ink.components[id as usize - 1];
        let ch = (c.y1 - c.y0 + 1) as f64;
        if bands.len() > 1 && ch > med_comp_h * 2.15 {
            let matched: Vec<usize> = bands
                .iter()
                .enumerate()
                .filter_map(|(i, b)| {
                    let ov = (c.y1.min(b.y1) - c.y0.max(b.y0) + 1) as f64;
                    (ov >= (med_comp_h * 0.55).min((b.y1 - b.y0 + 1) as f64 * 0.5)).then_some(i)
                })
                .collect();
            if matched.len() >= 2 {
                for idx in matched {
                    buckets[idx].push(id);
                }
                continue;
            }
        }
        let cy = centroid[id as usize];
        let mut best_row = 0usize;
        let mut best_dist = f64::INFINITY;
        for (i, b) in bands.iter().enumerate() {
            let d = if cy < b.y0 as f64 {
                b.y0 as f64 - cy
            } else if cy > b.y1 as f64 {
                cy - b.y1 as f64
            } else {
                0.0
            };
            if d < best_dist {
                best_dist = d;
                best_row = i;
            }
        }
        buckets[best_row].push(id);
    }

    let mut shared_ids = HashSet::new();
    let mut seen_ids = HashSet::new();
    for ids in &buckets {
        for &id in ids {
            if !seen_ids.insert(id) {
                shared_ids.insert(id);
            }
        }
    }

    let line_texts: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let raw_rows: Vec<Vec<Piece>> = buckets
        .iter()
        .enumerate()
        .map(|(i, ids)| {
            let row_txt = if line_texts.len() == buckets.len() { line_texts[i] } else { text };
            let use_band = ids.iter().any(|id| shared_ids.contains(id)).then_some(bands[i]);
            cluster_row(ink, ids, row_txt, true, use_band, &shared_ids)
        })
        .collect();

    let all_w: Vec<f64> = raw_rows
        .iter()
        .flatten()
        .map(|p| (p.x1 - p.x0 + 1) as f64)
        .collect();
    let w_med = median_f64(&all_w).max(1.0);
    let filtered: Vec<Vec<Piece>> = raw_rows
        .into_iter()
        .map(|pieces| {
            pieces
                .into_iter()
                .filter(|p| {
                    let pw = (p.x1 - p.x0 + 1) as f64;
                    let ph = (p.y1 - p.y0 + 1) as f64;
                    !(pw > w_med * 4.0 && ph < pw * 0.08)
                })
                .collect::<Vec<_>>()
        })
        .filter(|r| !r.is_empty())
        .collect();

    (!filtered.is_empty()).then_some(filtered)
}

// ============================================================================
// 3. Global Glyph Alignment (`glyphPriors.ts` + `glyphAlign.ts`)
// ============================================================================

fn glyph_prior(ch: &str) -> [f64; 4] {
    match ch {
        "!" => [1.44, -0.01, 0.24, 1.0],
        "\"" => [1.44, 0.96, 0.46, 2.0],
        "#" => [1.37, 0.02, 1.26, 1.0],
        "$" => [1.57, -0.19, 0.88, 1.0],
        "%" => [1.43, -0.02, 1.31, 1.0],
        "&" => [1.42, -0.02, 1.11, 1.0],
        "'" | "‘" | "’" | "′" => [1.44, 0.97, 0.21, 1.0],
        "(" | "[" => [1.50, -0.23, 0.49, 1.0],
        ")" | "]" => [1.51, -0.21, 0.52, 1.0],
        "*" => [1.36, 0.59, 0.72, 1.0],
        "+" => [1.03, 0.17, 0.88, 1.0],
        "," => [0.23, -0.29, 0.28, 1.0],
        "-" => [0.66, 0.52, 0.65, 1.0],
        "." => [0.19, -0.02, 0.20, 1.0],
        "/" => [1.53, -0.08, 0.69, 1.0],
        "0" => [1.38, -0.02, 1.04, 1.0],
        "1" => [1.40, -0.01, 0.49, 1.0],
        "2" | "3" | "5" | "6" | "7" | "8" | "9" => [1.39, -0.02, 0.91, 1.0],
        "4" => [1.40, -0.02, 0.98, 1.0],
        ":" => [0.89, 0.0, 0.23, 1.0],
        ";" => [0.81, -0.29, 0.30, 1.0],
        "<" | ">" => [1.01, 0.14, 0.80, 1.0],
        "=" => [0.83, 0.34, 0.84, 1.0],
        "?" => [1.43, -0.01, 0.76, 1.0],
        "@" => [1.31, -0.11, 1.44, 1.0],
        "I" => [1.40, 0.0, 0.61, 1.0],
        "M" => [1.40, -0.02, 1.38, 1.0],
        "Q" => [1.44, -0.11, 1.27, 1.0],
        "W" => [1.42, -0.01, 1.61, 1.0],
        "\\" => [1.53, -0.08, 0.81, 1.0],
        "^" => [1.45, 0.89, 0.80, 1.0],
        "_" => [-0.08, -0.24, 1.09, 1.0],
        "`" => [1.49, 1.14, 0.35, 1.0],
        "a" | "c" | "e" | "n" | "o" | "r" | "s" | "u" | "v" | "x" | "z" => [1.00, -0.02, 0.85, 1.0],
        "b" | "d" | "f" | "h" | "k" => [1.50, -0.02, 0.88, 1.0],
        "g" | "p" | "q" | "y" => [1.00, -0.60, 0.89, 1.0],
        "i" => [1.35, 0.0, 0.25, 1.0],
        "j" => [1.36, -0.73, 0.68, 1.0],
        "l" => [1.51, -0.02, 0.23, 1.0],
        "m" => [0.99, -0.02, 1.38, 1.0],
        "t" => [1.32, -0.02, 0.73, 1.0],
        "w" => [1.00, -0.01, 1.33, 1.0],
        "{" | "}" => [1.54, -0.29, 0.60, 1.0],
        "|" => [1.58, -0.21, 0.19, 1.0],
        "~" => [0.84, 0.56, 0.85, 1.0],
        "“" | "”" | "″" => [1.47, 0.97, 0.55, 2.0],
        "…" => [0.18, -0.02, 1.03, 3.0],
        "≤" | "≥" | "≠" => [1.06, -0.05, 0.83, 1.0],
        "₹" | "€" => [1.40, -0.02, 1.05, 1.0],
        "™" => [1.43, 0.61, 1.54, 2.0],
        "®" => [1.43, 0.06, 1.27, 1.0],
        _ => {
            if let Some(first) = ch.chars().next() {
                if first.is_ascii_uppercase() {
                    return [1.42, -0.02, 1.08, 1.0];
                }
            }
            [1.20, 0.0, 0.90, 1.0]
        }
    }
}

#[derive(Clone)]
struct AtomFeat {
    row: usize,
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
    area: usize,
    cols: Vec<u32>,
    col_top: Vec<i32>,
    col_bot: Vec<i32>,
    peak: u32,
}

#[derive(Clone)]
struct LetterSpec {
    c: String,
    space_before: bool,
    line_start: bool,
    row: Option<usize>,
    hint: Option<(f64, f64)>,
}

#[derive(Clone)]
enum AlignOp {
    SkipLetter(usize),
    Merge { letter: usize, atoms: Vec<usize> },
    Split { atoms: Vec<usize>, letters: Vec<usize>, cuts: Vec<i32> },
}

#[derive(Clone, Copy)]
struct BBox {
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
}

fn atom_feature(ink: &InkMap, piece: &Piece, row: usize) -> AtomFeat {
    let w = (piece.x1 - piece.x0 + 1).max(1) as usize;
    let cols = column_ink(ink, piece);
    let mut col_top = vec![1 << 29; w];
    let mut col_bot = vec![-1i32; w];
    for part in &piece.parts {
        let c = ink.components[part.comp as usize - 1];
        let from_x = c.x0.max(part.cut0).max(piece.x0);
        let to_x = c.x1.min(part.cut1.saturating_sub(1)).min(piece.x1);
        let from_y = c.y0.max(part.cut_y0.unwrap_or(i32::MIN)).max(piece.y0);
        let to_y = c.y1.min(part.cut_y1.map(|v| v - 1).unwrap_or(i32::MAX)).min(piece.y1);
        if from_x > to_x || from_y > to_y {
            continue;
        }
        for y in from_y..=to_y {
            let r_off = y as usize * ink.width;
            for x in from_x..=to_x {
                if ink.labels[r_off + x as usize] != part.comp {
                    continue;
                }
                let ci = (x - piece.x0) as usize;
                col_top[ci] = col_top[ci].min(y);
                col_bot[ci] = col_bot[ci].max(y);
            }
        }
    }
    let peak = (*cols.iter().max().unwrap_or(&1)).max(1);
    AtomFeat {
        row,
        x0: piece.x0,
        x1: piece.x1,
        y0: piece.y0,
        y1: piece.y1,
        area: piece.area,
        cols,
        col_top,
        col_bot,
        peak,
    }
}

fn combine_atoms(list: &[AtomFeat]) -> AtomFeat {
    let x0 = list.iter().map(|a| a.x0).min().unwrap_or(0);
    let x1 = list.iter().map(|a| a.x1).max().unwrap_or(0);
    let y0 = list.iter().map(|a| a.y0).min().unwrap_or(0);
    let y1 = list.iter().map(|a| a.y1).max().unwrap_or(0);
    let w = (x1 - x0 + 1).max(1) as usize;
    let mut cols = vec![0u32; w];
    let mut col_top = vec![1 << 29; w];
    let mut col_bot = vec![-1i32; w];
    let mut area = 0usize;
    for a in list {
        area += a.area;
        for c in 0..a.cols.len() {
            if a.cols[c] == 0 {
                continue;
            }
            let t = (a.x0 - x0) as usize + c;
            cols[t] += a.cols[c];
            col_top[t] = col_top[t].min(a.col_top[c]);
            col_bot[t] = col_bot[t].max(a.col_bot[c]);
        }
    }
    let peak = (*cols.iter().max().unwrap_or(&1)).max(1);
    AtomFeat {
        row: list[0].row,
        x0,
        x1,
        y0,
        y1,
        area,
        cols,
        col_top,
        col_bot,
        peak,
    }
}

fn sub_box(a: &AtomFeat, c0: usize, c1: usize) -> Option<BBox> {
    let mut x0: Option<usize> = None;
    let mut x1 = 0usize;
    let mut y0 = i32::MAX;
    let mut y1 = i32::MIN;
    for c in c0..c1.min(a.cols.len()) {
        if a.cols[c] == 0 {
            continue;
        }
        if x0.is_none() {
            x0 = Some(c);
        }
        x1 = c;
        y0 = y0.min(a.col_top[c]);
        y1 = y1.max(a.col_bot[c]);
    }
    x0.map(|s| BBox {
        x0: a.x0 + s as i32,
        x1: a.x0 + x1 as i32,
        y0,
        y1,
    })
}

fn split_atom_multi(a: &AtomFeat, priors: &[[f64; 4]], j: usize, m: usize) -> Option<(Vec<i32>, Vec<BBox>, f64)> {
    let w = (a.x1 - a.x0 + 1) as usize;
    if w < m * 2 {
        return None;
    }
    let weights: Vec<f64> = (0..m).map(|t| priors[j + t][2] + 0.1).collect();
    let total: f64 = weights.iter().sum();
    let mut cuts = Vec::with_capacity(m - 1);
    let mut boxes = Vec::with_capacity(m);
    let mut acc = 0.0;
    let mut prev = 0usize;
    let mut ink_sum = 0.0;

    for t in 0..(m - 1) {
        acc += weights[t];
        let target = (acc / total) * (w as f64);
        let reach_cols = (weights[t].min(weights[t + 1]) / total) * (w as f64) * 0.45;
        let from = (prev + 1).max((target - reach_cols).floor().max(1.0) as usize);
        let to = ((target + reach_cols).ceil() as usize).min(w.saturating_sub(1));
        if from > to {
            return None;
        }
        let col = thinnest_column(&a.cols, from, to, target);
        if col <= prev || col >= w {
            return None;
        }
        boxes.push(sub_box(a, prev, col)?);
        cuts.push(a.x0 + col as i32);
        ink_sum += a.cols[col] as f64 / a.peak.max(1) as f64;
        prev = col;
    }
    boxes.push(sub_box(a, prev, w)?);
    Some((cuts, boxes, ink_sum))
}

fn align_glyphs(atoms: &[AtomFeat], letters: &[LetterSpec]) -> Vec<AlignOp> {
    let k_len = atoms.len();
    let n_len = letters.len();
    if n_len == 0 {
        return Vec::new();
    }
    if k_len == 0 {
        return (0..n_len).map(AlignOp::SkipLetter).collect();
    }

    let areas: Vec<f64> = atoms.iter().map(|a| a.area as f64).collect();
    let med_area = median_f64(&areas).max(1.0);
    let priors: Vec<[f64; 4]> = letters.iter().map(|l| glyph_prior(&l.c)).collect();
    let tiny: Vec<bool> = atoms.iter().map(|a| (a.area as f64) < med_area * 0.15).collect();
    let widths: Vec<f64> = atoms
        .iter()
        .enumerate()
        .filter_map(|(i, a)| (!tiny[i]).then_some((a.x1 - a.x0 + 1) as f64))
        .collect();
    let med_w = median_f64(&widths).max(1.0);
    let wide_span = med_w * 4.5;

    let mut row_lead = vec![false; k_len];
    let mut reach = vec![f64::NEG_INFINITY; k_len];
    for i in 0..k_len {
        if i == 0 || atoms[i - 1].row != atoms[i].row {
            row_lead[i] = true;
        } else {
            let prev_w = (atoms[i - 1].x1 - atoms[i - 1].x0 + 1) as f64;
            reach[i] = if prev_w > wide_span {
                reach[i - 1]
            } else {
                reach[i - 1].max(atoms[i - 1].x1 as f64)
            };
            let mut lead = true;
            let mut t = i;
            while t > 0 {
                t -= 1;
                if atoms[t].row != atoms[i].row {
                    break;
                }
                if !tiny[t] {
                    lead = false;
                    break;
                }
            }
            row_lead[i] = lead;
        }
    }

    let sum_prior_w: f64 = priors.iter().map(|p| p[2]).sum();
    let sum_atom_w: f64 = atoms
        .iter()
        .enumerate()
        .map(|(i, a)| if tiny[i] { 0.0 } else { (a.x1 - a.x0 + 1) as f64 })
        .sum();
    let mut scale = (sum_atom_w / sum_prior_w.max(0.5)).max(4.0);
    let max_row = atoms.iter().map(|a| a.row).max().unwrap_or(0);
    let mut row_bases: Vec<Option<(f64, f64)>> = vec![None; max_row + 1];

    let mut ops = Vec::new();
    for _pass in 0..3 {
        let s_stride = n_len + 1;
        let mut cost = vec![f64::INFINITY; (k_len + 1) * s_stride];
        let mut kind = vec![0u8; (k_len + 1) * s_stride];
        let mut sz = vec![0u8; (k_len + 1) * s_stride];
        cost[0] = 0.0;

        let skip_atom: Vec<f64> = atoms
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let base_c = 0.4 + 3.6 * ((a.area as f64 / med_area).min(1.0)).sqrt();
                if (a.area as f64) < med_area * 0.03 {
                    return base_c;
                }
                let lg = if i == 0 || atoms[i - 1].row != a.row {
                    f64::INFINITY
                } else {
                    (a.x0 - atoms[i - 1].x1) as f64
                };
                let rg = if i + 1 == k_len || atoms[i + 1].row != a.row {
                    f64::INFINITY
                } else {
                    (atoms[i + 1].x0 - a.x1) as f64
                };
                if lg >= scale * 0.35 && rg >= scale * 0.35 {
                    base_c.max(2.8)
                } else {
                    base_c
                }
            })
            .collect();

        let glyph_cost = |bx: BBox, row: usize, li: usize| -> f64 {
            let [top, bottom, width, _] = priors[li];
            let w = (bx.x1 - bx.x0 + 1) as f64;
            let pad = 0.2 * scale;
            let lr = ((w + pad) / (width * scale + pad)).ln();
            let mut c = 2.0 * lr * lr;
            let cx = (bx.x0 + bx.x1) as f64 * 0.5;
            let h = (bx.y1 - bx.y0 + 1) as f64;
            if let Some((ba, bb)) = row_bases.get(row).copied().flatten() {
                let b = ba + bb * cx;
                let dt = (bx.y0 as f64 - (b - top * scale)) / scale;
                let db = (bx.y1 as f64 - (b - bottom * scale)) / scale;
                c += 0.5 * ((dt * dt).min(6.0) + (db * db).min(6.0));
            } else {
                let hr = ((h + pad) / ((top - bottom) * scale + pad)).ln();
                c += 0.5 * hr * hr;
            }
            if let Some((hx, hy)) = letters[li].hint {
                let dx = (cx - hx) / scale;
                let dy = ((bx.y0 + bx.y1) as f64 * 0.5 - hy) / scale;
                c += 0.65 * (dx * dx + dy * dy).min(25.0);
            }
            c
        };

        let mut width_before = vec![0.0f64; k_len + 1];
        for i in 0..k_len {
            width_before[i + 1] = width_before[i] + (atoms[i].x1 - atoms[i].x0 + 1) as f64;
        }
        let band = if n_len <= 450 { n_len } else { ((n_len as f64 * 0.3).ceil() as usize).max(120) };

        for i in 0..=k_len {
            let center = ((n_len as f64 * width_before[i]) / width_before[k_len].max(1.0)).round() as usize;
            let j_from = center.saturating_sub(band);
            let j_to = (center + band).min(n_len);

            // Build candidate merge groups of 1..=4 atoms
            let mut groups: Vec<(usize, BBox, f64, usize)> = Vec::new();
            if i < k_len {
                let mut bx = BBox {
                    x0: atoms[i].x0,
                    x1: atoms[i].x1,
                    y0: atoms[i].y0,
                    y1: atoms[i].y1,
                };
                let mut g_area = atoms[i].area;
                let mut gap_cost = 0.0;
                for n in 1..=4 {
                    if i + n > k_len {
                        break;
                    }
                    if n > 1 {
                        let a = &atoms[i + n - 1];
                        if a.row != atoms[i].row {
                            break;
                        }
                        let gap = (a.x0 - bx.x1) as f64 / scale;
                        if gap > 1.5 {
                            break;
                        }
                        let v_gap = 0.max(a.y0 - bx.y1).max(bx.y0 - a.y1) as f64;
                        if v_gap > 0.6 * scale {
                            break;
                        }
                        gap_cost += (gap - 0.25).max(0.0);
                        bx = BBox {
                            x0: bx.x0.min(a.x0),
                            x1: bx.x1.max(a.x1),
                            y0: bx.y0.min(a.y0),
                            y1: bx.y1.max(a.y1),
                        };
                        g_area += a.area;
                    }
                    groups.push((n, bx, gap_cost, g_area));
                }
            }

            for j in j_from..=j_to {
                let here = cost[i * s_stride + j];
                if !here.is_finite() {
                    continue;
                }
                if i < k_len {
                    let to = (i + 1) * s_stride + j;
                    let nc = here + skip_atom[i];
                    if nc < cost[to] {
                        cost[to] = nc;
                        kind[to] = 1;
                        sz[to] = 1;
                    }
                }
                if j < n_len {
                    let to = i * s_stride + j + 1;
                    let nc = here + 3.0;
                    if nc < cost[to] {
                        cost[to] = nc;
                        kind[to] = 2;
                        sz[to] = 1;
                    }
                }
                if i == k_len || j == n_len {
                    continue;
                }
                if let Some(target_r) = letters[j].row {
                    if atoms[i].row != target_r {
                        continue;
                    }
                }

                let join = if j == 0 {
                    0.0
                } else if row_lead[i] {
                    if letters[j].line_start {
                        0.0
                    } else if letters[j].space_before {
                        0.4
                    } else {
                        1.0
                    }
                } else {
                    let mut jc = if letters[j].line_start { 2.5 } else { 0.0 };
                    if (atoms[i].x1 as f64) <= reach[i] {
                        jc += 2.5;
                    }
                    let g = (atoms[i].x0 as f64 - reach[i]) / scale;
                    if g < 0.0 {
                        jc += (-g * 1.8).min(2.5);
                    }
                    if letters[j].space_before || letters[j].line_start {
                        jc += 1.2 * (0.45 - g).max(0.0);
                    } else {
                        jc += 0.5 * (g - 1.2).max(0.0);
                    }
                    jc
                };

                let strokes = priors[j][3] as usize;
                for &(n, bx, gap_cost, _g_area) in &groups {
                    let stroke_cost = if n < strokes {
                        0.9 * (strokes - n) as f64
                    } else {
                        0.25 * (n - strokes) as f64
                    };
                    let nc = here + join + gap_cost + stroke_cost + glyph_cost(bx, atoms[i].row, j);
                    let to = (i + n) * s_stride + j + 1;
                    if nc < cost[to] {
                        cost[to] = nc;
                        kind[to] = 3;
                        sz[to] = n as u8;
                    }
                }

                // Split 1 atom into 2..=8 joined cursive letters
                let a = &atoms[i];
                let aw = (a.x1 - a.x0 + 1) as f64;
                let mut expected = priors[j][2];
                for m in 2..=8 {
                    if j + m > n_len || letters[j + m - 1].line_start {
                        break;
                    }
                    if let Some(tr) = letters[j + m - 1].row {
                        if tr != a.row {
                            break;
                        }
                    }
                    expected += priors[j + m - 1][2];
                    let ratio = aw / (expected * scale);
                    if ratio < 0.55 {
                        break;
                    }
                    if ratio > 1.8 {
                        continue;
                    }
                    let to = (i + 1) * s_stride + j + m;
                    let floor = here + join + 0.8 * (m - 1) as f64 + 0.5 * ratio.ln().powi(2);
                    if floor >= cost[to] {
                        continue;
                    }
                    if let Some((_cuts, boxes, cut_ink)) = split_atom_multi(a, &priors, j, m) {
                        let mut nc = here + join + 0.8 * (m - 1) as f64 + cut_ink * 1.5;
                        for (t, &sbx) in boxes.iter().enumerate() {
                            nc += glyph_cost(sbx, a.row, j + t);
                            if t > 0 && letters[j + t].space_before {
                                nc += 1.35;
                            }
                        }
                        if nc < cost[to] {
                            cost[to] = nc;
                            kind[to] = 4;
                            sz[to] = (16 + m) as u8;
                        }
                    }
                }
            }
        }

        ops.clear();
        let (mut i, mut j) = (k_len, n_len);
        while i > 0 || j > 0 {
            let at = i * s_stride + j;
            let k = kind[at];
            let n = sz[at] as usize;
            if k == 1 {
                i -= 1;
            } else if k == 2 {
                ops.push(AlignOp::SkipLetter(j - 1));
                j -= 1;
            } else if k == 3 {
                ops.push(AlignOp::Merge {
                    letter: j - 1,
                    atoms: ((i - n)..i).collect(),
                });
                i -= n;
                j -= 1;
            } else if k == 4 {
                let na = n >> 4;
                let m = n & 15;
                let comb = if na == 1 {
                    atoms[i - 1].clone()
                } else {
                    combine_atoms(&atoms[(i - na)..i])
                };
                if let Some((cuts, _, _)) = split_atom_multi(&comb, &priors, j - m, m) {
                    ops.push(AlignOp::Split {
                        atoms: ((i - na)..i).collect(),
                        letters: ((j - m)..j).collect(),
                        cuts,
                    });
                }
                i -= na;
                j -= m;
            } else {
                break;
            }
        }
        ops.reverse();

        // Re-estimate scale & per-row baselines
        let mut scales = Vec::new();
        let mut row_pts: Vec<Vec<(f64, f64)>> = vec![Vec::new(); max_row + 1];
        for op in &ops {
            if let AlignOp::Merge { letter, atoms: at_idxs } = op {
                let row = atoms[at_idxs[0]].row;
                let x0 = at_idxs.iter().map(|&t| atoms[t].x0).min().unwrap_or(0);
                let x1 = at_idxs.iter().map(|&t| atoms[t].x1).max().unwrap_or(0);
                let y0 = at_idxs.iter().map(|&t| atoms[t].y0).min().unwrap_or(0);
                let y1 = at_idxs.iter().map(|&t| atoms[t].y1).max().unwrap_or(0);
                let p = priors[*letter];
                if p[0] - p[1] >= 0.8 {
                    scales.push((y1 - y0 + 1) as f64 / (p[0] - p[1]));
                }
                row_pts[row].push(((x0 + x1) as f64 * 0.5, y1 as f64 + p[1] * scale));
            }
        }
        if scales.len() < 2 {
            break;
        }
        scale = median_f64(&scales).max(4.0);
        for (r, pts) in row_pts.iter().enumerate() {
            if pts.len() >= 2 {
                let ys: Vec<f64> = pts.iter().map(|p| p.1).collect();
                row_bases[r] = Some((median_f64(&ys), 0.0));
            }
        }
    }
    ops
}

fn letter_specs(lines: &[String], row_count: Option<usize>) -> Vec<LetterSpec> {
    let mut out = Vec::new();
    let lock_rows = row_count == Some(lines.len());
    for (line_idx, line) in lines.iter().enumerate() {
        for (wi, word) in line.split_whitespace().enumerate() {
            for (ci, ch) in word.chars().enumerate() {
                out.push(LetterSpec {
                    c: ch.to_string(),
                    space_before: ci == 0 && wi > 0,
                    line_start: ci == 0 && wi == 0,
                    row: lock_rows.then_some(line_idx),
                    hint: None,
                });
            }
        }
    }
    out
}

fn match_letters(ink: &InkMap, row_pieces: &[Vec<Piece>], letters: &[LetterSpec], keep: Option<&[bool]>) -> Segmentation {
    let mut atom_pieces: Vec<Piece> = Vec::new();
    let mut feats: Vec<AtomFeat> = Vec::new();
    for (r, pieces) in row_pieces.iter().enumerate() {
        let mut sorted = pieces.clone();
        sorted.sort_by_key(|p| p.x0);
        for p in sorted {
            feats.push(atom_feature(ink, &p, r));
            atom_pieces.push(p);
        }
    }

    let ops = align_glyphs(&feats, letters);
    let mut placed: Vec<(usize, usize, Piece)> = Vec::new();
    let mut missing: Vec<String> = Vec::new();

    for op in ops {
        match op {
            AlignOp::SkipLetter(li) => missing.push(letters[li].c.clone()),
            AlignOp::Merge { letter, atoms } => {
                let parts: Vec<PiecePart> = atoms
                    .iter()
                    .flat_map(|&a| atom_pieces[a].parts.iter().copied())
                    .collect();
                placed.push((feats[atoms[0]].row, letter, measure_piece(ink, parts)));
            }
            AlignOp::Split { atoms, letters: l_idxs, cuts } => {
                let whole_parts: Vec<PiecePart> = atoms
                    .iter()
                    .flat_map(|&a| atom_pieces[a].parts.iter().copied())
                    .collect();
                let whole = measure_piece(ink, whole_parts);
                let row = feats[atoms[0]].row;
                let mut rest = Some(whole.clone());
                let mut parts_out = Vec::new();
                for cut in cuts {
                    if let Some(r_piece) = rest.take() {
                        if let Some((lp, rp)) = cut_piece(ink, &r_piece, cut) {
                            parts_out.push(lp);
                            rest = Some(rp);
                        } else {
                            break;
                        }
                    }
                }
                if let Some(r_piece) = rest {
                    parts_out.push(r_piece);
                }
                if parts_out.len() != l_idxs.len() {
                    placed.push((row, l_idxs[0], whole));
                    for &li in &l_idxs[1..] {
                        missing.push(letters[li].c.clone());
                    }
                } else {
                    for (&li, pc) in l_idxs.iter().zip(parts_out.into_iter()) {
                        placed.push((row, li, pc));
                    }
                }
            }
        }
    }

    let mut rows = Vec::new();
    for r in 0..row_pieces.len() {
        let mut mine: Vec<(usize, Piece)> = placed
            .iter()
            .filter(|(pr, li, _)| *pr == r && keep.and_then(|k| k.get(*li)).copied().unwrap_or(true))
            .map(|(_, li, pc)| (*li, pc.clone()))
            .collect();
        mine.sort_by_key(|(li, _)| *li);
        if mine.is_empty() {
            continue;
        }
        let mut row_text = String::new();
        let mut row_letters = Vec::new();
        let mut row_pcs = Vec::new();
        for (idx, (li, pc)) in mine.into_iter().enumerate() {
            let l = &letters[li];
            if idx > 0 && (l.space_before || l.line_start) {
                row_text.push(' ');
            }
            row_text.push_str(&l.c);
            row_letters.push(l.c.clone());
            row_pcs.push(pc);
        }
        rows.push(SampleRow {
            text: row_text,
            letters: row_letters,
            pieces: row_pcs,
        });
    }

    if rows.is_empty() {
        return Segmentation {
            rows: Vec::new(),
            error: Some("None of the text could be matched to the writing. Check the text matches the image.".to_string()),
            missing,
        };
    }
    let error = if letters.len() > 1 && missing.len() * 2 >= letters.len() {
        Some(format!(
            "Only {} of {} characters were found in the writing. Check that each typed line matches a line in the image.",
            letters.len() - missing.len(),
            letters.len()
        ))
    } else {
        None
    };
    Segmentation { rows, error, missing }
}

pub fn segment_sample(ink: &InkMap, text: &str) -> Segmentation {
    let lines: Vec<String> = text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return Segmentation {
            rows: Vec::new(),
            error: Some("Type the text that appears in the image.".to_string()),
            missing: Vec::new(),
        };
    }
    let Some(rows) = ink_rows(ink, text) else {
        return Segmentation {
            rows: Vec::new(),
            error: Some("No handwriting was found in this image.".to_string()),
            missing: Vec::new(),
        };
    };
    let specs = letter_specs(&lines, Some(rows.len()));
    match_letters(ink, &rows, &specs, None)
}

pub fn detect_glyph_template(ink: &InkMap) -> Option<(Segmentation, String)> {
    let u1 = "A B C D E F G H I J K L M";
    let u2 = "N O P Q R S T U V W X Y Z";
    let l1 = "a b c d e f g h i j k l m";
    let l2 = "n o p q r s t u v w x y z";
    let d1 = "0 1 2 3 4 5 6 7 8 9";
    let p1 = ". , ; : ! ? ' \" ( ) - _ / \\ | @ # $ % &";
    let p2a = "* + = < > ≤ ≥ ~ ^ ` [ ] { } , . ₹ € ™ ®";
    let p2b = "* + = < > ≤ ≥ ~ ^ ` [ ] { } , ₹ € ™ ®";

    let candidates: Vec<Vec<&str>> = vec![
        vec![u1, u2, l1, l2, d1, p1, p2a],
        vec![u1, u2, l1, l2, d1, p1, p2b],
        vec![u1, u2, l1, l2, d1],
        vec![u1, u2, l1, l2],
        vec![u1, u2],
        vec![l1, l2],
    ];

    let band_check = ink_rows(ink, "1\n2\n3\n4\n5\n6\n7")?;
    if band_check.len() < 2 {
        return None;
    }

    let mut best: Option<(Segmentation, String, i64)> = None;
    for lines in candidates {
        if lines.len() != band_check.len() {
            continue;
        }
        let joined = lines.join("\n");
        let Some(rows) = ink_rows(ink, &joined) else { continue };
        if rows.len() != lines.len() {
            continue;
        }
        let mut atom_diff = 0i64;
        let ok_counts = rows.iter().enumerate().all(|(idx, r)| {
            let target = letters_of(lines[idx]).len() as i64;
            let rl = r.len() as i64;
            atom_diff += (rl - target).abs();
            rl >= target - 4 && rl <= target + 14
        });
        if !ok_counts {
            continue;
        }
        let seg = segment_sample(ink, &joined);
        if seg.error.is_some() || seg.rows.len() != lines.len() || !seg.rows.iter().all(row_matched) {
            continue;
        }
        let total_expected: usize = lines.iter().map(|l| letters_of(l).len()).sum();
        if seg.missing.len() > 3.max(total_expected * 8 / 100) {
            continue;
        }
        let matched_cnt: usize = seg.rows.iter().map(|r| r.letters.len()).sum();
        let score = matched_cnt as i64 * 20 - seg.missing.len() as i64 * 50 - atom_diff * 5;
        if best.as_ref().map(|b| score > b.2).unwrap_or(true) {
            best = Some((seg, joined, score));
        }
    }
    best.map(|(seg, txt, _)| (seg, txt))
}

fn ai_char_for(letters: &[String], chars: &[AiChar]) -> Vec<Option<AiChar>> {
    let n = letters.len();
    let m = chars.len();
    let mut lcs = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if letters[i] == chars[j].c {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let mut out = vec![None; n];
    let (mut i, mut j) = (0usize, 0usize);
    while i < n && j < m {
        if letters[i] == chars[j].c {
            out[i] = Some(chars[j].clone());
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

pub fn segment_with_ai(ink: &InkMap, ai_lines: &[AiLine]) -> (Segmentation, String) {
    let is_header = |s: &str| -> bool {
        let lower = s.trim().to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "uppercase"
                | "uppercase letters"
                | "lowercase"
                | "lowercase letters"
                | "numbers"
                | "digits"
                | "punctuation"
                | "punctuation & symbols"
                | "punctuation and symbols"
                | "symbols"
                | "sample text"
        )
    };
    let cleaned: Vec<AiLine> = ai_lines
        .iter()
        .filter(|l| !l.text.trim().is_empty() && !is_header(&l.text))
        .cloned()
        .collect();
    let lines = if cleaned.is_empty() {
        ai_lines.iter().filter(|l| !l.text.trim().is_empty()).cloned().collect::<Vec<_>>()
    } else {
        cleaned
    };
    let text = lines.iter().map(|l| l.text.trim()).collect::<Vec<_>>().join("\n");
    if lines.is_empty() {
        return (
            Segmentation {
                rows: Vec::new(),
                error: Some("AI did not find any characters.".to_string()),
                missing: Vec::new(),
            },
            text,
        );
    }
    let Some(rows) = ink_rows(ink, &text) else {
        return (
            Segmentation {
                rows: Vec::new(),
                error: Some("No handwriting was found in this image.".to_string()),
                missing: Vec::new(),
            },
            text,
        );
    };

    let line_strs: Vec<String> = lines.iter().map(|l| l.text.trim().to_string()).collect();
    let mut specs = letter_specs(&line_strs, Some(rows.len()));
    let mut keep = Vec::new();
    let mut has_hints = false;
    let mut cursor = 0usize;

    for line in &lines {
        let own = letters_of(&line.text);
        let paired = ai_char_for(&own, &line.chars);
        for item in paired {
            keep.push(item.as_ref().map(|c| c.sure).unwrap_or(true));
            if let Some(ch) = item {
                let [x0, y0, x1, y1] = ch.box_norm;
                if cursor < specs.len() {
                    specs[cursor].hint = Some((
                        ((x0 + x1) * 0.5) * ink.width as f64,
                        ((y0 + y1) * 0.5) * ink.height as f64,
                    ));
                    has_hints = true;
                }
            }
            cursor += 1;
        }
    }

    let seg = match_letters(ink, &rows, &specs, Some(&keep));
    if !has_hints {
        if let Some((tmpl_seg, tmpl_txt)) = detect_glyph_template(ink) {
            let m_score = seg.rows.iter().filter(|r| row_matched(r)).map(|r| r.letters.len()).sum::<usize>() as i64
                - seg.missing.len() as i64 * 2;
            let t_score = tmpl_seg.rows.iter().filter(|r| row_matched(r)).map(|r| r.letters.len()).sum::<usize>() as i64
                - tmpl_seg.missing.len() as i64 * 2;
            if seg.error.is_some() || t_score >= m_score {
                return (tmpl_seg, tmpl_txt);
            }
        }
    }
    (seg, text)
}

// ============================================================================
// 4. Pure-Rust Contour Vectorizer & Binary TrueType (`.ttf` SFNT) Font Builder
// ============================================================================

#[derive(Debug, Clone, Copy)]
struct TtfPoint {
    x: i16,
    y: i16,
    on_curve: bool,
}

fn rdp_simplify(pts: &[(f64, f64)], eps: f64) -> Vec<(f64, f64)> {
    if pts.len() <= 3 {
        return pts.to_vec();
    }
    let (x1, y1) = pts[0];
    let (x2, y2) = pts[pts.len() - 1];
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len_sq = dx * dx + dy * dy;
    let mut max_d = 0.0f64;
    let mut idx = 0usize;
    for (i, &(px, py)) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
        let d = if len_sq < 1e-9 {
            (px - x1).hypot(py - y1)
        } else {
            let t = (((px - x1) * dx + (py - y1) * dy) / len_sq).clamp(0.0, 1.0);
            (px - (x1 + t * dx)).hypot(py - (y1 + t * dy))
        };
        if d > max_d {
            max_d = d;
            idx = i;
        }
    }
    if max_d > eps {
        let mut left = rdp_simplify(&pts[..=idx], eps);
        let right = rdp_simplify(&pts[idx..], eps);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![pts[0], pts[pts.len() - 1]]
    }
}

/// Traces binary bitmap (`mask` of size `gw x gh`) into TrueType quadratic contours.
/// In TrueType (`glyf`), outer contours wind clockwise in Y-up font coordinates and
/// inner holes wind counter-clockwise.
fn trace_glyph_contours<F, G>(
    mask: &[u8],
    gw: usize,
    gh: usize,
    min_loop_len: usize,
    to_x: F,
    to_y: G,
) -> Vec<Vec<TtfPoint>>
where
    F: Fn(f64) -> i16,
    G: Fn(f64) -> i16,
{
    // Directed grid boundary half-edges where ink (1) is on the right in Y-up coordinates
    // (which means ink is on the LEFT in Y-down image coordinates!):
    // - Top edge of pixel (x, y) where (x, y-1) is empty: (x, y) -> (x+1, y)
    // - Right edge of pixel (x, y) where (x+1, y) is empty: (x+1, y) -> (x+1, y+1)
    // - Bottom edge of pixel (x, y) where (x, y+1) is empty: (x+1, y+1) -> (x, y+1)
    // - Left edge of pixel (x, y) where (x-1, y) is empty: (x, y+1) -> (x, y)
    // Let's verify in Y-up: rectangle (0,0)-(1,1) in image -> (0,1)->(1,1)->(1,0)->(0,0), which is CLOCKWISE in Y-up!
    let mut adj: HashMap<(i32, i32), Vec<(i32, i32)>> = HashMap::new();
    let at = |x: i32, y: i32| -> bool {
        x >= 0 && y >= 0 && (x as usize) < gw && (y as usize) < gh && mask[y as usize * gw + x as usize] != 0
    };

    for y in 0..gh as i32 {
        for x in 0..gw as i32 {
            if !at(x, y) {
                continue;
            }
            if !at(x, y - 1) {
                adj.entry((x, y)).or_default().push((x + 1, y));
            }
            if !at(x + 1, y) {
                adj.entry((x + 1, y)).or_default().push((x + 1, y + 1));
            }
            if !at(x, y + 1) {
                adj.entry((x + 1, y + 1)).or_default().push((x, y + 1));
            }
            if !at(x - 1, y) {
                adj.entry((x, y + 1)).or_default().push((x, y));
            }
        }
    }

    let mut contours = Vec::new();
    let keys: Vec<(i32, i32)> = adj.keys().copied().collect();
    for start in keys {
        loop {
            let next_opt = adj.get_mut(&start).and_then(|v| v.pop());
            let Some(mut curr) = next_opt else { break };
            let mut raw_loop = vec![(start.0 as f64, start.1 as f64)];
            let mut prev = start;
            while curr != start {
                raw_loop.push((curr.0 as f64, curr.1 as f64));
                let dx = curr.0 - prev.0;
                let dy = curr.1 - prev.1;
                let Some(choices) = adj.get_mut(&curr) else { break };
                if choices.is_empty() {
                    break;
                }
                // At saddle corners, turn right in image space to keep ink connected cleanly
                let right_dir = (-dy, dx);
                let pick_idx = choices
                    .iter()
                    .position(|&(nx, ny)| (nx - curr.0, ny - curr.1) == right_dir)
                    .unwrap_or(choices.len() - 1);
                prev = curr;
                curr = choices.swap_remove(pick_idx);
            }
            if raw_loop.len() < min_loop_len {
                continue;
            }

            // Merge collinear grid steps first
            let mut corners = Vec::with_capacity(raw_loop.len());
            let m = raw_loop.len();
            for i in 0..m {
                let p0 = raw_loop[(i + m - 1) % m];
                let p1 = raw_loop[i];
                let p2 = raw_loop[(i + 1) % m];
                let cross = (p1.0 - p0.0) * (p2.1 - p1.1) - (p1.1 - p0.1) * (p2.0 - p1.0);
                if cross.abs() > 1e-6 {
                    corners.push(p1);
                }
            }
            if corners.len() < 3 {
                continue;
            }

            // Simplify closed polygon via RDP split at farthest vertex
            let half = corners.len() / 2;
            let mut seg1 = corners[..=half].to_vec();
            let mut seg2 = corners[half..].to_vec();
            seg2.push(corners[0]);
            seg1 = rdp_simplify(&seg1, 0.55);
            seg2 = rdp_simplify(&seg2, 0.55);
            seg1.pop();
            seg2.pop();
            seg1.extend(seg2);
            if seg1.len() < 3 {
                continue;
            }

            // Emit smooth TrueType quadratic spline: sharp corners stay on-curve, gentle bends become off-curve
            let k = seg1.len();
            let mut ttf_pts = Vec::with_capacity(k * 2);
            for i in 0..k {
                let prev_p = seg1[(i + k - 1) % k];
                let curr_p = seg1[i];
                let next_p = seg1[(i + 1) % k];
                let v1 = (curr_p.0 - prev_p.0, curr_p.1 - prev_p.1);
                let v2 = (next_p.0 - curr_p.0, next_p.1 - curr_p.1);
                let l1 = v1.0.hypot(v1.1);
                let l2 = v2.0.hypot(v2.1);
                let cos_a = if l1 > 1e-6 && l2 > 1e-6 {
                    (v1.0 * v2.0 + v1.1 * v2.1) / (l1 * l2)
                } else {
                    1.0
                };
                if cos_a < -0.25 || l1 > 9.0 || l2 > 9.0 {
                    ttf_pts.push(TtfPoint {
                        x: to_x(curr_p.0),
                        y: to_y(curr_p.1),
                        on_curve: true,
                    });
                } else {
                    let mx = (prev_p.0 + curr_p.0) * 0.5;
                    let my = (prev_p.1 + curr_p.1) * 0.5;
                    ttf_pts.push(TtfPoint {
                        x: to_x(mx),
                        y: to_y(my),
                        on_curve: true,
                    });
                    ttf_pts.push(TtfPoint {
                        x: to_x(curr_p.0),
                        y: to_y(curr_p.1),
                        on_curve: false,
                    });
                }
            }
            if ttf_pts.len() >= 3 {
                contours.push(ttf_pts);
            }
        }
    }
    contours
}

#[derive(Clone)]
struct SfntGlyph {
    codepoint: Option<u32>,
    advance_width: u16,
    lsb: i16,
    x_min: i16,
    y_min: i16,
    x_max: i16,
    y_max: i16,
    contours: Vec<Vec<TtfPoint>>,
}

fn encode_glyf_entry(g: &SfntGlyph) -> Vec<u8> {
    if g.contours.is_empty() {
        return Vec::new();
    }
    let mut buf = Vec::new();
    buf.extend_from_slice(&(g.contours.len() as i16).to_be_bytes());
    buf.extend_from_slice(&g.x_min.to_be_bytes());
    buf.extend_from_slice(&g.y_min.to_be_bytes());
    buf.extend_from_slice(&g.x_max.to_be_bytes());
    buf.extend_from_slice(&g.y_max.to_be_bytes());

    let mut pts = Vec::new();
    for c in &g.contours {
        pts.extend_from_slice(c);
        buf.extend_from_slice(&((pts.len() - 1) as u16).to_be_bytes());
    }
    buf.extend_from_slice(&0u16.to_be_bytes()); // instructionLength = 0

    let mut flags = Vec::with_capacity(pts.len());
    let mut x_bytes = Vec::new();
    let mut y_bytes = Vec::new();
    let (mut px, mut py) = (0i16, 0i16);

    for p in &pts {
        let mut fl = if p.on_curve { 0x01u8 } else { 0x00u8 };
        let dx = p.x - px;
        let dy = p.y - py;
        px = p.x;
        py = p.y;

        if dx == 0 {
            fl |= 0x10;
        } else if (-255..=255).contains(&dx) {
            fl |= 0x02;
            if dx > 0 {
                fl |= 0x10;
                x_bytes.push(dx as u8);
            } else {
                x_bytes.push((-dx) as u8);
            }
        } else {
            x_bytes.extend_from_slice(&dx.to_be_bytes());
        }

        if dy == 0 {
            fl |= 0x20;
        } else if (-255..=255).contains(&dy) {
            fl |= 0x04;
            if dy > 0 {
                fl |= 0x20;
                y_bytes.push(dy as u8);
            } else {
                y_bytes.push((-dy) as u8);
            }
        } else {
            y_bytes.extend_from_slice(&dy.to_be_bytes());
        }
        flags.push(fl);
    }

    buf.extend_from_slice(&flags);
    buf.extend_from_slice(&x_bytes);
    buf.extend_from_slice(&y_bytes);
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
    buf
}

fn sfnt_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    let mut chunks = data.chunks_exact(4);
    for ch in &mut chunks {
        sum = sum.wrapping_add(u32::from_be_bytes([ch[0], ch[1], ch[2], ch[3]]));
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut tail = [0u8; 4];
        tail[..rem.len()].copy_from_slice(rem);
        sum = sum.wrapping_add(u32::from_be_bytes(tail));
    }
    sum
}

fn build_cmap_table(code_to_gid: &BTreeMap<u32, u16>) -> Vec<u8> {
    // Format 4 for BMP (<= 0xFFFF) + Format 12 for full Unicode
    let mut bmp: Vec<(u16, u16)> = code_to_gid
        .iter()
        .filter_map(|(&cp, &gid)| (cp <= 0xFFFE).then_some((cp as u16, gid)))
        .collect();
    bmp.sort_by_key(|&(cp, _)| cp);

    let mut fmt4 = Vec::new();
    let seg_count = bmp.len() + 1;
    let seg_count_x2 = (seg_count * 2) as u16;
    let entry_selector = (seg_count as f64).log2().floor().max(0.0) as u16;
    let search_range = 2u16 * (1u16 << entry_selector);
    let range_shift = seg_count_x2.saturating_sub(search_range);

    fmt4.extend_from_slice(&4u16.to_be_bytes()); // format
    let fmt4_len = (16 + seg_count * 8) as u16;
    fmt4.extend_from_slice(&fmt4_len.to_be_bytes());
    fmt4.extend_from_slice(&0u16.to_be_bytes()); // language
    fmt4.extend_from_slice(&seg_count_x2.to_be_bytes());
    fmt4.extend_from_slice(&search_range.to_be_bytes());
    fmt4.extend_from_slice(&entry_selector.to_be_bytes());
    fmt4.extend_from_slice(&range_shift.to_be_bytes());

    for &(cp, _) in &bmp {
        fmt4.extend_from_slice(&cp.to_be_bytes()); // endCode
    }
    fmt4.extend_from_slice(&0xFFFFu16.to_be_bytes());
    fmt4.extend_from_slice(&0u16.to_be_bytes()); // reservedPad
    for &(cp, _) in &bmp {
        fmt4.extend_from_slice(&cp.to_be_bytes()); // startCode
    }
    fmt4.extend_from_slice(&0xFFFFu16.to_be_bytes());
    for &(cp, gid) in &bmp {
        let delta = (gid as i32 - cp as i32) as i16;
        fmt4.extend_from_slice(&delta.to_be_bytes()); // idDelta
    }
    fmt4.extend_from_slice(&1i16.to_be_bytes());
    for _ in 0..seg_count {
        fmt4.extend_from_slice(&0u16.to_be_bytes()); // idRangeOffset
    }

    let mut fmt12 = Vec::new();
    fmt12.extend_from_slice(&12u16.to_be_bytes());
    fmt12.extend_from_slice(&0u16.to_be_bytes());
    let fmt12_len = (16 + code_to_gid.len() * 12) as u32;
    fmt12.extend_from_slice(&fmt12_len.to_be_bytes());
    fmt12.extend_from_slice(&0u32.to_be_bytes()); // language
    fmt12.extend_from_slice(&(code_to_gid.len() as u32).to_be_bytes());
    for (&cp, &gid) in code_to_gid {
        fmt12.extend_from_slice(&cp.to_be_bytes());
        fmt12.extend_from_slice(&cp.to_be_bytes());
        fmt12.extend_from_slice(&(gid as u32).to_be_bytes());
    }

    // Header + 3 encoding records: (0,3)->fmt4, (3,1)->fmt4, (3,10)->fmt12
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_be_bytes()); // version
    out.extend_from_slice(&3u16.to_be_bytes()); // numTables
    let off_fmt4 = 4u32 + 3 * 8;
    let off_fmt12 = off_fmt4 + fmt4.len() as u32;

    // Platform 0 (Unicode), Encoding 3 (BMP)
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&3u16.to_be_bytes());
    out.extend_from_slice(&off_fmt4.to_be_bytes());
    // Platform 3 (Windows), Encoding 1 (Unicode BMP)
    out.extend_from_slice(&3u16.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&off_fmt4.to_be_bytes());
    // Platform 3 (Windows), Encoding 10 (Unicode full)
    out.extend_from_slice(&3u16.to_be_bytes());
    out.extend_from_slice(&10u16.to_be_bytes());
    out.extend_from_slice(&off_fmt12.to_be_bytes());

    out.extend_from_slice(&fmt4);
    out.extend_from_slice(&fmt12);
    out
}

fn build_name_table(family: &str) -> Vec<u8> {
    let ps_name: String = family
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(48)
        .collect();
    let ps = if ps_name.is_empty() { "CustomHandwriting".to_string() } else { ps_name };
    let entries: [(u16, String); 6] = [
        (1, family.to_string()),
        (2, "Regular".to_string()),
        (3, format!("{ps}-Regular")),
        (4, family.to_string()),
        (5, "Version 1.0".to_string()),
        (6, ps),
    ];

    let mut str_pool = Vec::new();
    let mut records = Vec::new();
    for (name_id, val) in &entries {
        let utf16: Vec<u8> = val.encode_utf16().flat_map(|u| u.to_be_bytes()).collect();
        let offset = str_pool.len() as u16;
        let length = utf16.len() as u16;
        str_pool.extend_from_slice(&utf16);
        // Platform 3 (Windows), Encoding 1 (UCS-2), Language 0x0409 (en-US)
        records.push((3u16, 1u16, 0x0409u16, *name_id, length, offset));
    }

    let count = records.len() as u16;
    let string_offset = 6 + count * 12;
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_be_bytes()); // format
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&string_offset.to_be_bytes());
    for (pid, eid, lid, nid, len, off) in records {
        out.extend_from_slice(&pid.to_be_bytes());
        out.extend_from_slice(&eid.to_be_bytes());
        out.extend_from_slice(&lid.to_be_bytes());
        out.extend_from_slice(&nid.to_be_bytes());
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&off.to_be_bytes());
    }
    out.extend_from_slice(&str_pool);
    out
}

fn assemble_sfnt_ttf(family_name: &str, ascender: i16, descender: i16, glyphs: &[SfntGlyph]) -> Vec<u8> {
    let num_glyphs = glyphs.len() as u16;
    let mut glyf = Vec::new();
    let mut loca = Vec::with_capacity((glyphs.len() + 1) * 4);
    let mut hmtx = Vec::with_capacity(glyphs.len() * 4);
    let mut code_to_gid = BTreeMap::new();

    let (mut global_xmin, mut global_ymin, mut global_xmax, mut global_ymax) = (0i16, 0i16, 500i16, 800i16);
    let mut max_points = 0u16;
    let mut max_contours = 0u16;
    let mut max_adv = 500u16;

    for (gid, g) in glyphs.iter().enumerate() {
        loca.extend_from_slice(&(glyf.len() as u32).to_be_bytes());
        let encoded = encode_glyf_entry(g);
        if !encoded.is_empty() {
            global_xmin = global_xmin.min(g.x_min);
            global_ymin = global_ymin.min(g.y_min);
            global_xmax = global_xmax.max(g.x_max);
            global_ymax = global_ymax.max(g.y_max);
            let pts_cnt: usize = g.contours.iter().map(|c| c.len()).sum();
            max_points = max_points.max(pts_cnt as u16);
            max_contours = max_contours.max(g.contours.len() as u16);
        }
        glyf.extend_from_slice(&encoded);
        max_adv = max_adv.max(g.advance_width);
        hmtx.extend_from_slice(&g.advance_width.to_be_bytes());
        hmtx.extend_from_slice(&g.lsb.to_be_bytes());
        if let Some(cp) = g.codepoint {
            code_to_gid.insert(cp, gid as u16);
        }
    }
    loca.extend_from_slice(&(glyf.len() as u32).to_be_bytes());
    if glyf.is_empty() {
        glyf.extend_from_slice(&[0u8; 4]);
    }

    // `head` (54 bytes)
    let mut head = Vec::with_capacity(54);
    head.extend_from_slice(&0x00010000u32.to_be_bytes()); // version 1.0
    head.extend_from_slice(&0x00010000u32.to_be_bytes()); // fontRevision 1.0
    head.extend_from_slice(&0u32.to_be_bytes()); // checkSumAdjustment placeholder at offset 8
    head.extend_from_slice(&0x5F0F3CF5u32.to_be_bytes()); // magicNumber
    head.extend_from_slice(&0x000Bu16.to_be_bytes()); // flags
    head.extend_from_slice(&UNITS_PER_EM.to_be_bytes());
    head.extend_from_slice(&0i64.to_be_bytes()); // created
    head.extend_from_slice(&0i64.to_be_bytes()); // modified
    head.extend_from_slice(&global_xmin.to_be_bytes());
    head.extend_from_slice(&global_ymin.to_be_bytes());
    head.extend_from_slice(&global_xmax.to_be_bytes());
    head.extend_from_slice(&global_ymax.to_be_bytes());
    head.extend_from_slice(&0u16.to_be_bytes()); // macStyle
    head.extend_from_slice(&8u16.to_be_bytes()); // lowestRecPPEM
    head.extend_from_slice(&2i16.to_be_bytes()); // fontDirectionHint
    head.extend_from_slice(&1i16.to_be_bytes()); // indexToLocFormat = 1 (32-bit loca)
    head.extend_from_slice(&0i16.to_be_bytes()); // glyphDataFormat

    // `hhea` (36 bytes)
    let mut hhea = Vec::with_capacity(36);
    hhea.extend_from_slice(&0x00010000u32.to_be_bytes());
    hhea.extend_from_slice(&ascender.to_be_bytes());
    hhea.extend_from_slice(&descender.to_be_bytes());
    hhea.extend_from_slice(&0i16.to_be_bytes()); // lineGap
    hhea.extend_from_slice(&max_adv.to_be_bytes());
    hhea.extend_from_slice(&global_xmin.to_be_bytes()); // minLeftSideBearing
    hhea.extend_from_slice(&0i16.to_be_bytes()); // minRightSideBearing
    hhea.extend_from_slice(&global_xmax.to_be_bytes()); // xMaxExtent
    hhea.extend_from_slice(&1i16.to_be_bytes()); // caretSlopeRise
    hhea.extend_from_slice(&0i16.to_be_bytes()); // caretSlopeRun
    hhea.extend_from_slice(&0i16.to_be_bytes()); // caretOffset
    hhea.extend_from_slice(&[0u8; 8]); // reserved
    hhea.extend_from_slice(&0i16.to_be_bytes()); // metricDataFormat
    hhea.extend_from_slice(&num_glyphs.to_be_bytes());

    // `maxp` (32 bytes, version 1.0)
    let mut maxp = Vec::with_capacity(32);
    maxp.extend_from_slice(&0x00010000u32.to_be_bytes());
    maxp.extend_from_slice(&num_glyphs.to_be_bytes());
    maxp.extend_from_slice(&max_points.max(4).to_be_bytes());
    maxp.extend_from_slice(&max_contours.max(1).to_be_bytes());
    maxp.extend_from_slice(&[0u8; 22]);

    // `OS/2` (version 4, 96 bytes)
    let mut os2 = Vec::with_capacity(96);
    os2.extend_from_slice(&4u16.to_be_bytes()); // version
    os2.extend_from_slice(&500i16.to_be_bytes()); // xAvgCharWidth
    os2.extend_from_slice(&400u16.to_be_bytes()); // usWeightClass (Regular)
    os2.extend_from_slice(&5u16.to_be_bytes()); // usWidthClass (Medium)
    os2.extend_from_slice(&0u16.to_be_bytes()); // fsType
    os2.extend_from_slice(&650i16.to_be_bytes()); // ySubscriptXSize
    os2.extend_from_slice(&600i16.to_be_bytes()); // ySubscriptYSize
    os2.extend_from_slice(&0i16.to_be_bytes());
    os2.extend_from_slice(&75i16.to_be_bytes());
    os2.extend_from_slice(&650i16.to_be_bytes()); // ySuperscriptXSize
    os2.extend_from_slice(&600i16.to_be_bytes());
    os2.extend_from_slice(&0i16.to_be_bytes());
    os2.extend_from_slice(&350i16.to_be_bytes());
    os2.extend_from_slice(&50i16.to_be_bytes()); // yStrikeoutSize
    os2.extend_from_slice(&300i16.to_be_bytes()); // yStrikeoutPosition
    os2.extend_from_slice(&0i16.to_be_bytes()); // sFamilyClass
    os2.extend_from_slice(&[0u8; 10]); // panose
    os2.extend_from_slice(&1u32.to_be_bytes()); // ulUnicodeRange1
    os2.extend_from_slice(&[0u8; 12]); // ulUnicodeRange2..4
    os2.extend_from_slice(b"PDFS"); // achVendID
    os2.extend_from_slice(&0x0040u16.to_be_bytes()); // fsSelection (REGULAR)
    let first_cp = code_to_gid.keys().next().copied().unwrap_or(32).min(0xFFFF) as u16;
    let last_cp = code_to_gid.keys().next_back().copied().unwrap_or(122).min(0xFFFF) as u16;
    os2.extend_from_slice(&first_cp.to_be_bytes());
    os2.extend_from_slice(&last_cp.to_be_bytes());
    os2.extend_from_slice(&ascender.to_be_bytes()); // sTypoAscender
    os2.extend_from_slice(&descender.to_be_bytes()); // sTypoDescender
    os2.extend_from_slice(&0i16.to_be_bytes()); // sTypoLineGap
    os2.extend_from_slice(&(ascender.max(0) as u16).to_be_bytes()); // usWinAscent
    os2.extend_from_slice(&((-descender).max(0) as u16).to_be_bytes()); // usWinDescent
    os2.extend_from_slice(&1u32.to_be_bytes()); // ulCodePageRange1
    os2.extend_from_slice(&0u32.to_be_bytes()); // ulCodePageRange2
    os2.extend_from_slice(&500i16.to_be_bytes()); // sxHeight
    os2.extend_from_slice(&700i16.to_be_bytes()); // sCapHeight
    os2.extend_from_slice(&0u16.to_be_bytes()); // usDefaultChar
    os2.extend_from_slice(&32u16.to_be_bytes()); // usBreakChar
    os2.extend_from_slice(&1u16.to_be_bytes()); // usMaxContext

    // `post` (version 3.0, 32 bytes)
    let mut post = Vec::with_capacity(32);
    post.extend_from_slice(&0x00030000u32.to_be_bytes());
    post.extend_from_slice(&0i32.to_be_bytes()); // italicAngle
    post.extend_from_slice(&(-100i16).to_be_bytes()); // underlinePosition
    post.extend_from_slice(&50i16.to_be_bytes()); // underlineThickness
    post.extend_from_slice(&0u32.to_be_bytes()); // isFixedPitch
    post.extend_from_slice(&[0u8; 16]);

    let cmap = build_cmap_table(&code_to_gid);
    let name = build_name_table(if family_name.trim().is_empty() { "My Handwriting" } else { family_name.trim() });

    let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
        (*b"OS/2", os2),
        (*b"cmap", cmap),
        (*b"glyf", glyf),
        (*b"head", head),
        (*b"hhea", hhea),
        (*b"hmtx", hmtx),
        (*b"loca", loca),
        (*b"maxp", maxp),
        (*b"name", name),
        (*b"post", post),
    ];
    tables.sort_by_key(|(tag, _)| *tag);

    let num_tables = tables.len() as u16;
    let entry_selector = (num_tables as f64).log2().floor() as u16;
    let search_range = (1u16 << entry_selector) * 16;
    let range_shift = num_tables * 16 - search_range;

    let mut font_bytes = Vec::new();
    font_bytes.extend_from_slice(&0x00010000u32.to_be_bytes()); // sfntVersion TrueType
    font_bytes.extend_from_slice(&num_tables.to_be_bytes());
    font_bytes.extend_from_slice(&search_range.to_be_bytes());
    font_bytes.extend_from_slice(&entry_selector.to_be_bytes());
    font_bytes.extend_from_slice(&range_shift.to_be_bytes());

    let dir_end = 12 + tables.len() * 16;
    let mut offset = dir_end as u32;
    let mut head_offset = 0usize;

    for (tag, data) in &tables {
        if tag == b"head" {
            head_offset = offset as usize;
        }
        let csum = sfnt_checksum(data);
        let len = data.len() as u32;
        font_bytes.extend_from_slice(tag);
        font_bytes.extend_from_slice(&csum.to_be_bytes());
        font_bytes.extend_from_slice(&offset.to_be_bytes());
        font_bytes.extend_from_slice(&len.to_be_bytes());
        let padded_len = (data.len() + 3) & !3;
        offset += padded_len as u32;
    }

    for (_, data) in &tables {
        font_bytes.extend_from_slice(data);
        while font_bytes.len() % 4 != 0 {
            font_bytes.push(0);
        }
    }

    let whole_sum = sfnt_checksum(&font_bytes);
    let adj = 0xB1B0AFBAu32.wrapping_sub(whole_sum);
    if head_offset + 12 <= font_bytes.len() {
        font_bytes[(head_offset + 8)..(head_offset + 12)].copy_from_slice(&adj.to_be_bytes());
    }
    font_bytes
}

fn fit_baseline(row: &SampleRow) -> impl Fn(f64) -> f64 {
    let mut pts: Vec<(f64, f64)> = row
        .pieces
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let ch = row.letters.get(i)?;
            let first = ch.chars().next()?;
            if BASELINE_EXCLUDED.contains(first) || !first.is_alphanumeric() {
                return None;
            }
            Some(((p.x0 + p.x1) as f64 * 0.5, p.y1 as f64))
        })
        .collect();
    if pts.is_empty() {
        pts = row
            .pieces
            .iter()
            .map(|p| ((p.x0 + p.x1) as f64 * 0.5, p.y1 as f64))
            .collect();
    }
    let (mx, my, offset, slope) = if pts.len() < 3 {
        let ys: Vec<f64> = pts.iter().map(|p| p.1).collect();
        (0.0, median_f64(&ys), 0.0, 0.0)
    } else {
        let n = pts.len() as f64;
        let mx: f64 = pts.iter().map(|p| p.0).sum::<f64>() / n;
        let my: f64 = pts.iter().map(|p| p.1).sum::<f64>() / n;
        let (mut sxx, mut sxy) = (0.0f64, 0.0f64);
        for &(x, y) in &pts {
            sxx += (x - mx) * (x - mx);
            sxy += (x - mx) * (y - my);
        }
        let slope = if sxx > 1e-6 { (sxy / sxx).clamp(-0.3, 0.3) } else { 0.0 };
        let res: Vec<f64> = pts.iter().map(|&(x, y)| y - (my + slope * (x - mx))).collect();
        let offset = median_f64(&res);
        (mx, my, offset, slope)
    };
    move |x: f64| my + offset + slope * (x - mx)
}

pub fn build_font_from_samples(family_name: &str, samples: &[(&InkMap, &[SampleRow])]) -> Result<BuiltFont, String> {
    struct Cand<'a> {
        ink: &'a InkMap,
        piece: Piece,
        base: f64,
        scale: f64,
    }
    let mut candidates: BTreeMap<String, Vec<Cand<'_>>> = BTreeMap::new();
    let mut space_gaps: Vec<f64> = Vec::new();

    for &(ink, rows) in samples {
        let matched: Vec<&SampleRow> = rows.iter().filter(|r| row_matched(r)).collect();
        if matched.is_empty() {
            continue;
        }
        let baselines: Vec<_> = matched.iter().map(|r| fit_baseline(r)).collect();
        let (mut xh, mut cap, mut heights) = (Vec::new(), Vec::new(), Vec::new());

        for (r_idx, row) in matched.iter().enumerate() {
            for (i, p) in row.pieces.iter().enumerate() {
                let ch = &row.letters[i];
                let h = baselines[r_idx]((p.x0 + p.x1) as f64 * 0.5) - p.y0 as f64;
                heights.push((p.y1 - p.y0 + 1) as f64);
                if let Some(fc) = ch.chars().next() {
                    if X_HEIGHT_LETTERS.contains(fc) {
                        xh.push(h);
                    } else if CAP_HEIGHT_LETTERS.contains(fc) {
                        cap.push(h);
                    }
                }
            }
        }
        let scale = if xh.len() >= 2 {
            X_HEIGHT_UNITS / median_f64(&xh)
        } else if !cap.is_empty() {
            CAP_HEIGHT_UNITS / median_f64(&cap)
        } else {
            CAP_HEIGHT_UNITS / median_f64(&heights)
        };
        if !scale.is_finite() || scale <= 0.0 {
            continue;
        }

        for (r_idx, row) in matched.iter().enumerate() {
            let word_lens: Vec<usize> = row.text.split_whitespace().map(|w| w.chars().count()).collect();
            let mut idx = 0usize;
            for (wi, wl) in word_lens.iter().enumerate() {
                idx += *wl;
                if wi + 1 < word_lens.len() && idx < row.pieces.len() && idx > 0 {
                    let gap = row.pieces[idx].x0 - row.pieces[idx - 1].x1;
                    if gap > 0 {
                        space_gaps.push(gap as f64 * scale);
                    }
                }
            }
            for (i, piece) in row.pieces.iter().enumerate() {
                let ch = row.letters[i].clone();
                let base = baselines[r_idx]((piece.x0 + piece.x1) as f64 * 0.5);
                candidates.entry(ch).or_default().push(Cand {
                    ink,
                    piece: piece.clone(),
                    base,
                    scale,
                });
            }
        }
    }

    if candidates.is_empty() {
        return Err("No line matched its text yet.".to_string());
    }

    let space_med = if space_gaps.is_empty() { 300.0 } else { median_f64(&space_gaps) };
    let space_w = (space_med - SIDE_BEARING * 2.0).round().clamp(160.0, 600.0) as u16;

    let mut glyphs = vec![
        SfntGlyph {
            codepoint: None,
            advance_width: 500,
            lsb: 0,
            x_min: 0,
            y_min: 0,
            x_max: 0,
            y_max: 0,
            contours: Vec::new(),
        },
        SfntGlyph {
            codepoint: Some(32),
            advance_width: space_w,
            lsb: 0,
            x_min: 0,
            y_min: 0,
            x_max: 0,
            y_max: 0,
            contours: Vec::new(),
        },
        SfntGlyph {
            codepoint: Some(160),
            advance_width: space_w,
            lsb: 0,
            x_min: 0,
            y_min: 0,
            x_max: 0,
            y_max: 0,
            contours: Vec::new(),
        },
    ];

    let mut top_max = 800i16;
    let mut bot_min = -250i16;
    let mut chars_out = Vec::new();
    let pad = 2i32;

    for (ch, list) in candidates {
        let Some(cp) = ch.chars().next().map(|c| c as u32) else { continue };
        if cp == 32 || cp == 160 {
            continue;
        }
        let ws: Vec<f64> = list.iter().map(|c| (c.piece.x1 - c.piece.x0 + 1) as f64 * c.scale).collect();
        let hs: Vec<f64> = list.iter().map(|c| (c.piece.y1 - c.piece.y0 + 1) as f64 * c.scale).collect();
        let as_: Vec<f64> = list.iter().map(|c| c.piece.area as f64 * c.scale * c.scale).collect();
        let ds: Vec<f64> = list.iter().map(|c| (c.piece.y1 as f64 - c.base) * c.scale).collect();
        let mw = median_f64(&ws).max(1.0);
        let mh = median_f64(&hs).max(1.0);
        let ma = median_f64(&as_).max(1.0);
        let md = median_f64(&ds);

        let mut best_i = 0usize;
        let mut best_s = f64::INFINITY;
        for i in 0..list.len() {
            let sc = (ws[i] / mw).ln().abs()
                + (hs[i] / mh).ln().abs()
                + 0.5 * (as_[i] / ma).ln().abs()
                + (ds[i] - md).abs() / mh;
            if sc < best_s {
                best_s = sc;
                best_i = i;
            }
        }
        let chosen = &list[best_i];
        let gw = (chosen.piece.x1 - chosen.piece.x0 + 1 + pad * 2) as usize;
        let gh = (chosen.piece.y1 - chosen.piece.y0 + 1 + pad * 2) as usize;
        let mut mask = vec![0u8; gw * gh];
        for part in &chosen.piece.parts {
            let c = chosen.ink.components[part.comp as usize - 1];
            let fx = c.x0.max(part.cut0);
            let tx = c.x1.min(part.cut1.saturating_sub(1));
            let fy = c.y0.max(part.cut_y0.unwrap_or(i32::MIN));
            let ty = c.y1.min(part.cut_y1.map(|v| v - 1).unwrap_or(i32::MAX));
            for y in fy..=ty {
                for x in fx..=tx {
                    if chosen.ink.labels[y as usize * chosen.ink.width + x as usize] == part.comp {
                        let mx = (x - chosen.piece.x0 + pad) as usize;
                        let my = (y - chosen.piece.y0 + pad) as usize;
                        mask[my * gw + mx] = 1;
                    }
                }
            }
        }

        let scale = chosen.scale;
        let base = chosen.base;
        let py0 = chosen.piece.y0 as f64;
        let to_x = |px: f64| -> i16 {
            ((px - pad as f64) * scale + SIDE_BEARING).round().clamp(-16000.0, 16000.0) as i16
        };
        let to_y = |py: f64| -> i16 {
            ((base - (py - pad as f64 + py0)) * scale).round().clamp(-16000.0, 16000.0) as i16
        };

        let contours = trace_glyph_contours(
            &mask,
            gw,
            gh,
            if chosen.piece.area < 25 { 4 } else { 6 },
            to_x,
            to_y,
        );
        let (mut x_min, mut y_min, mut x_max, mut y_max) = (i16::MAX, i16::MAX, i16::MIN, i16::MIN);
        for c in &contours {
            for p in c {
                x_min = x_min.min(p.x);
                y_min = y_min.min(p.y);
                x_max = x_max.max(p.x);
                y_max = y_max.max(p.y);
            }
        }
        if contours.is_empty() {
            x_min = 0;
            y_min = 0;
            x_max = 0;
            y_max = 0;
        } else {
            top_max = top_max.max(y_max);
            bot_min = bot_min.min(y_min);
        }
        let adv = (((chosen.piece.x1 - chosen.piece.x0 + 1) as f64) * scale + SIDE_BEARING * 2.0)
            .round()
            .clamp(80.0, 4000.0) as u16;
        glyphs.push(SfntGlyph {
            codepoint: Some(cp),
            advance_width: adv,
            lsb: if contours.is_empty() { 0 } else { x_min },
            x_min,
            y_min,
            x_max,
            y_max,
            contours,
        });
        chars_out.push(ch);
    }

    glyphs.sort_by_key(|g| match g.codepoint {
        None => 0,
        Some(cp) => cp + 1,
    });
    chars_out.sort();
    let bytes = assemble_sfnt_ttf(family_name, top_max, bot_min, &glyphs);
    Ok(BuiltFont { bytes, chars: chars_out })
}

// ============================================================================
// 5. Browser Sample Image Loader, AI Transcribe & `SampleFontDialog` Component
// ============================================================================

async fn load_sample_image(file: &web_sys::File) -> Result<(InkMap, String, String), String> {
    let url = web_sys::Url::create_object_url_with_blob(file)
        .map_err(|_| "Could not create object URL.".to_string())?;
    let img = web_sys::HtmlImageElement::new().map_err(|_| "Could not create image.".to_string())?;
    img.set_decoding("async");
    img.set_src(&url);
    JsFuture::from(img.decode())
        .await
        .map_err(|_| "Image could not be decoded.".to_string())?;

    let is_svg = file.type_() == "image/svg+xml" || file.name().to_ascii_lowercase().ends_with(".svg");
    let mut nat_w = img.natural_width() as f64;
    let mut nat_h = img.natural_height() as f64;
    if is_svg && (nat_w <= 0.0 || nat_h <= 0.0 || (nat_w == 300.0 && nat_h == 150.0)) {
        if let Ok(txt_val) = JsFuture::from(file.text()).await {
            if let Some(svg_txt) = txt_val.as_string() {
                if let Ok(re) = regex::Regex::new(r#"viewBox\s*=\s*["']\s*[-+\d.]+\s+[-+\d.]+\s+([\d.]+)\s+([\d.]+)"#) {
                    if let Some(caps) = re.captures(&svg_txt) {
                        nat_w = caps.get(1).and_then(|m| m.as_str().parse().ok()).unwrap_or(nat_w);
                        nat_h = caps.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(nat_h);
                    }
                }
            }
        }
    }
    if nat_w <= 0.0 {
        nat_w = 1600.0;
    }
    if nat_h <= 0.0 {
        nat_h = 400.0;
    }
    let longest = nat_w.max(nat_h);
    let scale = if is_svg { 3000.0 / longest } else { (3000.0 / longest).min(1.0) };
    let w = (nat_w * scale).round().max(1.0) as u32;
    let h = (nat_h * scale).round().max(1.0) as u32;

    let doc = web_sys::window()
        .and_then(|win| win.document())
        .ok_or_else(|| "Document unavailable.".to_string())?;
    let canvas: web_sys::HtmlCanvasElement = doc
        .create_element("canvas")
        .map_err(|_| "Canvas unavailable.")?
        .dyn_into()
        .map_err(|_| "Canvas cast failed.")?;
    canvas.set_width(w);
    canvas.set_height(h);
    let ctx: web_sys::CanvasRenderingContext2d = canvas
        .get_context("2d")
        .ok()
        .flatten()
        .ok_or_else(|| "2D context unavailable.")?
        .dyn_into()
        .map_err(|_| "2D context cast failed.")?;
    ctx.set_fill_style_str("#ffffff");
    ctx.fill_rect(0.0, 0.0, w as f64, h as f64);
    let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(&img, 0.0, 0.0, w as f64, h as f64);

    let img_data = ctx
        .get_image_data(0.0, 0.0, w as f64, h as f64)
        .map_err(|_| "Could not read sample pixels.".to_string())?;
    let ink = build_ink_map(&img_data.data().0, w as usize, h as usize);

    let ai_scale = (1200.0 / (w.max(h) as f64)).min(1.0);
    let sw = ((w as f64) * ai_scale).round().max(1.0) as u32;
    let sh = ((h as f64) * ai_scale).round().max(1.0) as u32;
    let small: web_sys::HtmlCanvasElement = doc
        .create_element("canvas")
        .map_err(|_| "Canvas unavailable.")?
        .dyn_into()
        .map_err(|_| "Canvas cast failed.")?;
    small.set_width(sw);
    small.set_height(sh);
    if let Ok(Some(sctx_obj)) = small.get_context("2d") {
        if let Ok(sctx) = sctx_obj.dyn_into::<web_sys::CanvasRenderingContext2d>() {
            let _ = sctx.draw_image_with_html_canvas_element_and_dw_and_dh(&canvas, 0.0, 0.0, sw as f64, sh as f64);
        }
    }
    let ai_img = small
        .to_data_url_with_type_and_encoder_options("image/jpeg", &JsValue::from_f64(0.85))
        .unwrap_or_default();

    Ok((ink, url, ai_img))
}

async fn read_handwriting_ai(image_data: &str) -> Result<Vec<AiLine>, String> {
    let win = web_sys::window().ok_or_else(|| "Browser window unavailable.".to_string())?;
    let ctrl = web_sys::AbortController::new().map_err(|_| "AbortController unavailable.".to_string())?;
    let ctrl_timeout = ctrl.clone();
    let timer_cb = Closure::once(move || {
        ctrl_timeout.abort();
    });
    let timer_id = win
        .set_timeout_with_callback_and_timeout_and_arguments_0(timer_cb.as_ref().unchecked_ref(), 18_000)
        .unwrap_or(0);
    timer_cb.forget();

    let opts = web_sys::RequestInit::new();
    opts.set_method("POST");
    opts.set_signal(Some(&ctrl.signal()));
    let headers = web_sys::Headers::new().map_err(|_| "Headers unavailable.")?;
    let _ = headers.set("Content-Type", "application/json");
    let key = get_gemini_api_key();
    if !key.is_empty() {
        let _ = headers.set(GEMINI_KEY_HEADER, &key);
    }
    opts.set_headers(&headers);
    let payload = serde_json::json!({
        "imageData": image_data,
        "mimeType": "image/jpeg"
    })
    .to_string();
    opts.set_body(&JsValue::from_str(&payload));

    let req = web_sys::Request::new_with_str_and_init("/api/transcribe-handwriting", &opts)
        .map_err(|_| "Could not build request.".to_string())?;
    let fetch_res = JsFuture::from(win.fetch_with_request(&req)).await;
    win.clear_timeout_with_handle(timer_id);

    let resp_val = match fetch_res {
        Ok(v) => v,
        Err(_) => {
            if ctrl.signal().aborted() {
                return Err("AI took too long to read this image. Try again, or split it into smaller samples.".to_string());
            }
            return Err("Could not reach the handwriting transcription service.".to_string());
        }
    };
    let resp: web_sys::Response = resp_val.dyn_into().map_err(|_| "Invalid response.")?;
    let body_text = if let Ok(tp) = resp.text() {
        JsFuture::from(tp).await.ok().and_then(|v| v.as_string()).unwrap_or_default()
    } else {
        String::new()
    };
    let parsed: serde_json::Value = serde_json::from_str(&body_text).unwrap_or_else(|_| serde_json::json!({}));
    if !resp.ok() {
        if let Some(err_str) = parsed.get("error").and_then(|v| v.as_str()) {
            return Err(err_str.to_string());
        }
        return Err(match resp.status() {
            404 => "The AI service is not available on this deployment.".to_string(),
            413 => "This image is too large for AI reading. Try a smaller or cropped image.".to_string(),
            408 | 504 => "AI took too long to read this image. Try again, or split it into smaller samples.".to_string(),
            st => format!("AI could not read the image (error {st})."),
        });
    }

    let mut lines = Vec::new();
    if let Some(arr) = parsed.get("lines").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(s) = item.as_str() {
                lines.push(AiLine {
                    text: s.to_string(),
                    chars: Vec::new(),
                });
            } else if let Some(obj) = item.as_object() {
                let text = obj.get("text").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                let mut chars = Vec::new();
                if let Some(carr) = obj.get("chars").and_then(|v| v.as_array()) {
                    for ch_v in carr {
                        let c = ch_v.get("c").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                        let sure = ch_v.get("sure").and_then(|v| v.as_bool()).unwrap_or(true);
                        if let Some(b) = ch_v.get("box").and_then(|v| v.as_array()) {
                            if b.len() == 4 {
                                let b0 = b[0].as_f64().unwrap_or(0.0);
                                let b1 = b[1].as_f64().unwrap_or(0.0);
                                let b2 = b[2].as_f64().unwrap_or(0.0);
                                let b3 = b[3].as_f64().unwrap_or(0.0);
                                chars.push(AiChar {
                                    c,
                                    box_norm: [b0, b1, b2, b3],
                                    sure,
                                });
                            }
                        }
                    }
                }
                lines.push(AiLine { text, chars });
            }
        }
    }
    if !lines.iter().any(|l| !l.text.trim().is_empty()) {
        return Err("AI found no handwriting in this image.".to_string());
    }
    Ok(lines)
}

#[derive(Clone)]
struct SampleEntry {
    id: u32,
    name: String,
    url: String,
    ai_image: String,
    ink: InkMap,
    text: String,
    rows: Vec<SampleRow>,
    error: Option<String>,
    not_found: Vec<String>,
    reading: bool,
    ai_note: Option<String>,
}

/// Registers raw `.ttf`/`.otf` bytes into browser `FontFace` + `document.fonts` and returns the CSS family name.
pub async fn register_font_bytes_in_browser(raw_name: &str, bytes: &[u8]) -> Result<String, String> {
    let clean: String = raw_name
        .trim()
        .trim_start_matches("Custom ")
        .chars()
        .filter(|c| *c != '"' && *c != '\'' && *c != '\\')
        .take(40)
        .collect();
    let family = format!("Custom {}", if clean.is_empty() { "Handwriting" } else { &clean });

    let win = web_sys::window().ok_or_else(|| "Window unavailable.".to_string())?;
    let font_face_ctor = js_sys::Reflect::get(&win, &JsValue::from_str("FontFace"))
        .map_err(|_| "FontFace API unavailable.".to_string())?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| "FontFace constructor unavailable.".to_string())?;
    let u8_arr = js_sys::Uint8Array::from(bytes);
    let args = js_sys::Array::of2(&JsValue::from_str(&family), &u8_arr.buffer());
    let face = js_sys::Reflect::construct(&font_face_ctor, &args)
        .map_err(|_| "Invalid font binary.".to_string())?;
    let load_fn = js_sys::Reflect::get(&face, &JsValue::from_str("load"))
        .map_err(|_| "FontFace.load unavailable.".to_string())?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| "FontFace.load invalid.".to_string())?;
    let promise = load_fn
        .call0(&face)
        .map_err(|_| "FontFace load failed.".to_string())?
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| "FontFace load did not return Promise.".to_string())?;
    let loaded_face = JsFuture::from(promise)
        .await
        .map_err(|_| "Generated font could not be loaded by browser.".to_string())?;

    let doc = win.document().ok_or_else(|| "Document unavailable.".to_string())?;
    let fonts = js_sys::Reflect::get(&doc, &JsValue::from_str("fonts"))
        .map_err(|_| "document.fonts unavailable.".to_string())?;
    let add_fn = js_sys::Reflect::get(&fonts, &JsValue::from_str("add"))
        .map_err(|_| "document.fonts.add unavailable.".to_string())?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| "document.fonts.add invalid.".to_string())?;
    let _ = add_fn.call1(&fonts, &loaded_face);
    Ok(family)
}

#[component]
pub fn SampleFontDialog(
    on_close: Callback<()>,
    on_create: Callback<(String, Vec<u8>)>,
) -> impl IntoView {
    let samples = RwSignal::new(Vec::<SampleEntry>::new());
    let active_id = RwSignal::new(Option::<u32>::None);
    let selection = RwSignal::new(Option::<(usize, usize)>::None);
    let font_name = RwSignal::new("My handwriting".to_string());
    let busy = RwSignal::new(Option::<&'static str>::None); // "load" | "build"
    let dragging = RwSignal::new(false);
    let error = RwSignal::new(Option::<String>::None);
    let next_id = RwSignal::new(1u32);
    let file_ref = NodeRef::<leptos::html::Input>::new();

    on_cleanup(move || {
        if let Some(list) = samples.try_get_untracked() {
            for s in list {
                revoke_blob_url(&s.url);
            }
        }
    });

    let run_ai_for = move |id: u32, ai_image: String| {
        samples.update(|list| {
            if let Some(s) = list.iter_mut().find(|x| x.id == id) {
                s.reading = true;
                s.ai_note = None;
            }
        });
        selection.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            match read_handwriting_ai(&ai_image).await {
                Ok(ai_lines) => {
                    samples.update(|list| {
                        if let Some(s) = list.iter_mut().find(|x| x.id == id) {
                            let (seg, txt) = segment_with_ai(&s.ink, &ai_lines);
                            let count: usize = seg
                                .rows
                                .iter()
                                .filter(|r| row_matched(r))
                                .map(|r| r.letters.len())
                                .sum();
                            s.text = txt;
                            s.rows = seg.rows;
                            s.error = seg.error;
                            s.not_found = seg.missing;
                            s.reading = false;
                            s.ai_note = Some(format!(
                                "AI found {count} glyph{}. Click any box to check, merge or split it before creating the font.",
                                if count == 1 { "" } else { "s" }
                            ));
                        }
                    });
                }
                Err(msg) => {
                    samples.update(|list| {
                        if let Some(s) = list.iter_mut().find(|x| x.id == id) {
                            if let Some((tmpl, txt)) = detect_glyph_template(&s.ink) {
                                let count: usize = tmpl.rows.iter().filter(|r| row_matched(r)).map(|r| r.letters.len()).sum();
                                s.text = txt;
                                s.rows = tmpl.rows;
                                s.error = tmpl.error;
                                s.not_found = tmpl.missing;
                                s.reading = false;
                                s.ai_note = Some(format!(
                                    "Detected {count} template glyphs automatically. Click any box to check, merge or split it."
                                ));
                            } else if !s.text.trim().is_empty() {
                                let seg = segment_sample(&s.ink, &s.text);
                                s.rows = seg.rows;
                                s.error = seg.error;
                                s.not_found = seg.missing;
                                s.reading = false;
                                s.ai_note = Some(format!("{msg} Re-aligned using the current text."));
                            } else {
                                s.reading = false;
                                s.ai_note = Some(format!("{msg} Type the text yourself instead."));
                            }
                        }
                    });
                }
            }
        });
    };

    let add_files = move |files: Vec<web_sys::File>| {
        let valid: Vec<web_sys::File> = files
            .into_iter()
            .filter(|f| {
                let t = f.type_();
                let n = f.name().to_ascii_lowercase();
                matches!(t.as_str(), "image/png" | "image/jpeg" | "image/webp" | "image/svg+xml")
                    || n.ends_with(".png")
                    || n.ends_with(".jpg")
                    || n.ends_with(".jpeg")
                    || n.ends_with(".webp")
                    || n.ends_with(".svg")
            })
            .collect();
        if valid.is_empty() {
            error.set(Some("Use a PNG, JPG, WEBP or SVG image.".to_string()));
            return;
        }
        busy.set(Some("load"));
        error.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            for file in valid {
                let fname = file.name();
                match load_sample_image(&file).await {
                    Ok((ink, url, ai_image)) => {
                        let id = next_id.get_untracked();
                        next_id.set(id + 1);
                        if let Some((tmpl, txt)) = detect_glyph_template(&ink) {
                            let count: usize = tmpl.rows.iter().filter(|r| row_matched(r)).map(|r| r.letters.len()).sum();
                            samples.update(|list| {
                                list.push(SampleEntry {
                                    id,
                                    name: fname,
                                    url,
                                    ai_image,
                                    ink,
                                    text: txt,
                                    rows: tmpl.rows,
                                    error: tmpl.error,
                                    not_found: tmpl.missing,
                                    reading: false,
                                    ai_note: Some(format!(
                                        "Detected {count} glyphs. Click any box to check, merge or split it before creating the font."
                                    )),
                                });
                            });
                            active_id.set(Some(id));
                            selection.set(None);
                        } else {
                            let ai_copy = ai_image.clone();
                            samples.update(|list| {
                                list.push(SampleEntry {
                                    id,
                                    name: fname,
                                    url,
                                    ai_image,
                                    ink,
                                    text: String::new(),
                                    rows: Vec::new(),
                                    error: None,
                                    not_found: Vec::new(),
                                    reading: false,
                                    ai_note: None,
                                });
                            });
                            active_id.set(Some(id));
                            selection.set(None);
                            run_ai_for(id, ai_copy);
                        }
                    }
                    Err(_) => {
                        error.set(Some(format!("{fname} could not be read. Use a PNG, JPG, WEBP or SVG file.")));
                    }
                }
            }
            busy.set(None);
        });
    };

    let covered_chars = Signal::derive(move || {
        let mut set = HashSet::<String>::new();
        for s in samples.get() {
            for row in &s.rows {
                if row_matched(row) {
                    for ch in &row.letters {
                        set.insert(ch.clone());
                    }
                }
            }
        }
        set
    });

    let build_now = move || -> Option<BuiltFont> {
        busy.set(Some("build"));
        error.set(None);
        let list = samples.get_untracked();
        let refs: Vec<(&InkMap, &[SampleRow])> = list.iter().map(|s| (&s.ink, s.rows.as_slice())).collect();
        let res = build_font_from_samples(&font_name.get_untracked(), &refs);
        busy.set(None);
        match res {
            Ok(f) => Some(f),
            Err(e) => {
                error.set(Some(e));
                None
            }
        }
    };

    view! {
        <Modal
            title="Make a font from your handwriting"
            close_label="Close sample font dialog"
            width="lg"
            on_close=on_close
        >
            <div class="am-sf">
                <div class="am-sf-side">
                    <p class="am-sf-intro">
                        "Upload a PNG, JPG or SVG of your handwriting. AI reads every character, then each letter is cut out and turned into a pure-Rust TrueType font."
                    </p>

                    <div class="am-sf-tabs" role="tablist" aria-label="Samples">
                        {move || {
                            let cur_id = active_id.get();
                            samples
                                .get()
                                .into_iter()
                                .enumerate()
                                .map(|(idx, s)| {
                                    let sid = s.id;
                                    let is_act = cur_id == Some(sid);
                                    view! {
                                        <span class=if is_act { "am-sf-tab active" } else { "am-sf-tab" }>
                                            <button
                                                type="button"
                                                role="tab"
                                                aria-selected=is_act.to_string()
                                                on:click=move |_| {
                                                    active_id.set(Some(sid));
                                                    selection.set(None);
                                                }
                                            >
                                                {format!("Sample {}", idx + 1)}
                                            </button>
                                            <button
                                                type="button"
                                                class="am-sf-tab-x"
                                                aria-label=format!("Remove sample {}", idx + 1)
                                                on:click=move |_| {
                                                    let mut next_active = active_id.get_untracked();
                                                    samples.update(|list| {
                                                        if let Some(pos) = list.iter().position(|x| x.id == sid) {
                                                            let removed = list.remove(pos);
                                                            let _ = revoke_blob_url_delayed(removed.url, 1000);
                                                            if next_active == Some(sid) {
                                                                next_active = list.get(pos.saturating_sub(1)).map(|x| x.id);
                                                            }
                                                        }
                                                    });
                                                    active_id.set(next_active);
                                                    selection.set(None);
                                                }
                                            >
                                                <Icon kind=IconKind::X size=12 />
                                            </button>
                                        </span>
                                    }
                                })
                                .collect_view()
                        }}
                        {move || (!samples.get().is_empty()).then(|| view! {
                            <button
                                type="button"
                                class="btn secondary btn-sm"
                                disabled=move || busy.get() == Some("load")
                                on:click=move |_| {
                                    if let Some(inp) = file_ref.get() {
                                        inp.click();
                                    }
                                }
                            >
                                <Icon kind=IconKind::ImagePlus size=14 />
                                {move || if busy.get() == Some("load") { "Reading…" } else { "Add sample" }}
                            </button>
                        })}
                        <input
                            node_ref=file_ref
                            type="file"
                            accept=ACCEPT_SAMPLE
                            multiple
                            hidden
                            on:change=move |ev| {
                                let input: web_sys::HtmlInputElement = event_target(&ev);
                                let mut out = Vec::new();
                                if let Some(fl) = input.files() {
                                    for i in 0..fl.length() {
                                        if let Some(f) = fl.get(i) {
                                            out.push(f);
                                        }
                                    }
                                }
                                input.set_value("");
                                if !out.is_empty() {
                                    add_files(out);
                                }
                            }
                        />
                    </div>

                    {move || {
                        let cur_opt = active_id.get().and_then(|id| samples.get().into_iter().find(|s| s.id == id));
                        match cur_opt {
                            Some(cur) => {
                                let cid = cur.id;
                                let ai_img = cur.ai_image.clone();
                                let reading = cur.reading;
                                let matched_rows = cur.rows.iter().filter(|r| row_matched(r)).count();
                                let total_rows = cur.rows.len();
                                let cur_text = cur.text.clone();
                                let cur_err = cur.error.clone();
                                let not_found = cur.not_found.clone();
                                let rows_list = cur.rows.clone();
                                view! {
                                    <>
                                        <div class="am-sf-field">
                                            <div class="am-sf-field-head">
                                                <label for="am-sf-text">"What does it say?"</label>
                                                <div style="display:flex;gap:6px;">
                                                    <button
                                                        type="button"
                                                        class="btn secondary btn-sm"
                                                        disabled=reading
                                                        title="Re-detect glyph boxes from current text"
                                                        on:click=move |_| {
                                                            selection.set(None);
                                                            samples.update(|list| {
                                                                if let Some(s) = list.iter_mut().find(|x| x.id == cid) {
                                                                    let seg = segment_sample(&s.ink, &s.text);
                                                                    s.rows = seg.rows;
                                                                    s.error = seg.error;
                                                                    s.not_found = seg.missing;
                                                                }
                                                            });
                                                        }
                                                    >
                                                        <Icon kind=IconKind::RotateCcw size=13 />
                                                        "Re-detect"
                                                    </button>
                                                    <button
                                                        type="button"
                                                        class="btn secondary btn-sm"
                                                        disabled=reading
                                                        on:click=move |_| run_ai_for(cid, ai_img.clone())
                                                    >
                                                        <Icon kind=IconKind::Sparkles size=14 />
                                                        {if reading { "Reading…" } else { "Read with AI" }}
                                                    </button>
                                                </div>
                                            </div>
                                            <textarea
                                                id="am-sf-text"
                                                class="am-textarea am-sf-text"
                                                prop:value=cur_text.clone()
                                                rows="5"
                                                spellcheck="false"
                                                disabled=reading
                                                placeholder=if reading { "AI is reading each character…" } else { "Type the text exactly as written, one line per row of writing." }
                                                on:input=move |ev| {
                                                    let txt = event_target_value(&ev);
                                                    selection.set(None);
                                                    samples.update(|list| {
                                                        if let Some(s) = list.iter_mut().find(|x| x.id == cid) {
                                                            let seg = segment_sample(&s.ink, &txt);
                                                            s.text = txt;
                                                            s.rows = seg.rows;
                                                            s.error = seg.error;
                                                            s.not_found = seg.missing;
                                                        }
                                                    });
                                                }
                                            />
                                            {cur.ai_note.map(|n| view! { <p class="am-sf-note">{n}</p> })}
                                        </div>

                                        {(!reading && !cur_text.trim().is_empty()).then(|| {
                                            if let Some(err_txt) = cur_err {
                                                view! {
                                                    <p class="am-sf-status off" role="alert">
                                                        <Icon kind=IconKind::TriangleAlert size=14 />
                                                        {err_txt}
                                                    </p>
                                                }.into_any()
                                            } else {
                                                let all_ok = matched_rows == total_rows && total_rows > 0;
                                                let uniq_missing: Vec<String> = {
                                                    let mut seen = HashSet::new();
                                                    not_found.into_iter().filter(|c| seen.insert(c.clone())).collect()
                                                };
                                                view! {
                                                    <div class="am-sf-summary" aria-live="polite">
                                                        <p class=if all_ok { "am-sf-status ok" } else { "am-sf-status off" }>
                                                            <Icon kind=if all_ok { IconKind::CheckCircle2 } else { IconKind::TriangleAlert } size=14 />
                                                            {format!("{matched_rows} of {total_rows} lines matched")}
                                                        </p>
                                                        {(!uniq_missing.is_empty()).then(|| view! {
                                                            <p class="am-sf-note">
                                                                {format!("Not found in the writing: {}", uniq_missing.join(" "))}
                                                            </p>
                                                        })}
                                                        <ul class="am-sf-rows">
                                                            {rows_list.into_iter().map(|row| {
                                                                let ok = row_matched(&row);
                                                                let p_len = row.pieces.len();
                                                                let l_len = row.letters.len();
                                                                view! {
                                                                    <li class=if ok { "ok" } else { "off" }>
                                                                        <span class="am-sf-row-text">{row.text}</span>
                                                                        <span class="am-sf-row-count">{format!("{p_len}/{l_len}")}</span>
                                                                    </li>
                                                                }
                                                            }).collect_view()}
                                                        </ul>
                                                    </div>
                                                }.into_any()
                                            }
                                        })}
                                    </>
                                }.into_any()
                            }
                            None => view! {
                                <div class="am-sf-empty">
                                    <p>{format!("Write with a dark pen on plain paper and leave a clear gap between lines. An alphabet, digits and a sentence like “{DEFAULT_TEXT}” cover most characters.")}</p>
                                </div>
                            }.into_any(),
                        }
                    }}
                </div>

                <div class="am-sf-main">
                    {move || {
                        let cur_opt = active_id.get().and_then(|id| samples.get().into_iter().find(|s| s.id == id));
                        match cur_opt {
                            Some(cur) => {
                                let cid = cur.id;
                                let iw = cur.ink.width.max(1);
                                let ih = cur.ink.height.max(1);
                                let label_sz = ((iw.min(ih * 4) as f64) * 0.012).max(14.0);
                                let sel = selection.get();
                                let rows_svg = cur.rows.clone();
                                let sel_info = sel.and_then(|(r, i)| {
                                    cur.rows.get(r).map(|row| {
                                        let ch_lbl = row.letters.get(i).cloned().unwrap_or_else(|| "extra piece".to_string());
                                        let can_merge = i + 1 < row.pieces.len();
                                        (r, i, ch_lbl, can_merge)
                                    })
                                });

                                view! {
                                    <>
                                        <div class="am-sf-stage">
                                            <div class="am-sf-canvas">
                                                <img src=cur.url.clone() alt=format!("Handwriting sample {}", cur.name) />
                                                <svg viewBox=format!("0 0 {iw} {ih}") preserveAspectRatio="none" aria-hidden="true">
                                                    {rows_svg.into_iter().enumerate().flat_map(|(r, row)| {
                                                        let ok = row_matched(&row);
                                                        let letters = row.letters.clone();
                                                        row.pieces.into_iter().enumerate().map(move |(i, p)| {
                                                            let is_act = sel == Some((r, i));
                                                            let cls = format!(
                                                                "am-sf-piece {} {}",
                                                                if ok { "ok" } else { "off" },
                                                                if is_act { "active" } else { "" }
                                                            );
                                                            let lbl = letters.get(i).cloned().unwrap_or_else(|| "?".to_string());
                                                            let rx = p.x0 - 2;
                                                            let ry = p.y0 - 2;
                                                            let rw = (p.x1 - p.x0 + 5).max(4);
                                                            let rh = (p.y1 - p.y0 + 5).max(4);
                                                            let tx = (p.x0 + p.x1) as f64 * 0.5;
                                                            let ty = (p.y0 - 6) as f64;
                                                            view! {
                                                                <g
                                                                    class=cls
                                                                    on:click=move |_| {
                                                                        selection.set(if is_act { None } else { Some((r, i)) });
                                                                    }
                                                                >
                                                                    <rect x=rx y=ry width=rw height=rh rx="3" />
                                                                    <text x=tx y=ty font-size=label_sz text-anchor="middle">{lbl}</text>
                                                                </g>
                                                            }
                                                        }).collect::<Vec<_>>()
                                                    }).collect_view()}
                                                </svg>
                                            </div>
                                        </div>

                                        <div class="am-sf-actions">
                                            {match sel_info {
                                                Some((r_idx, p_idx, ch_lbl, can_merge)) => view! {
                                                    <>
                                                        <span>"Selected: " <strong>{ch_lbl}</strong></span>
                                                        <button
                                                            type="button"
                                                            class="btn secondary btn-sm"
                                                            disabled=!can_merge
                                                            on:click=move |_| {
                                                                samples.update(|list| {
                                                                    if let Some(s) = list.iter_mut().find(|x| x.id == cid) {
                                                                        if let Some(row) = s.rows.get_mut(r_idx) {
                                                                            if p_idx + 1 < row.pieces.len() {
                                                                                let merged = merge_pieces(&s.ink, &row.pieces[p_idx], &row.pieces[p_idx + 1]);
                                                                                row.pieces.splice(p_idx..=(p_idx + 1), [merged]);
                                                                            }
                                                                        }
                                                                    }
                                                                });
                                                                selection.set(None);
                                                            }
                                                        >
                                                            <Icon kind=IconKind::Merge size=14 />
                                                            "Merge with next"
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn secondary btn-sm"
                                                            on:click=move |_| {
                                                                samples.update(|list| {
                                                                    if let Some(s) = list.iter_mut().find(|x| x.id == cid) {
                                                                        if let Some(row) = s.rows.get_mut(r_idx) {
                                                                            if p_idx < row.pieces.len() {
                                                                                if let Some(halves) = split_piece(&s.ink, &row.pieces[p_idx]) {
                                                                                    row.pieces.splice(p_idx..=p_idx, halves);
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                });
                                                                selection.set(None);
                                                            }
                                                        >
                                                            <Icon kind=IconKind::Scissors size=14 />
                                                            "Split"
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn secondary btn-sm"
                                                            on:click=move |_| {
                                                                samples.update(|list| {
                                                                    if let Some(s) = list.iter_mut().find(|x| x.id == cid) {
                                                                        if let Some(row) = s.rows.get_mut(r_idx) {
                                                                            if p_idx < row.pieces.len() {
                                                                                row.pieces.remove(p_idx);
                                                                            }
                                                                        }
                                                                    }
                                                                });
                                                                selection.set(None);
                                                            }
                                                        >
                                                            <Icon kind=IconKind::Trash2 size=14 />
                                                            "Remove"
                                                        </button>
                                                    </>
                                                }.into_any(),
                                                None => view! {
                                                    <span class="am-sf-hint">"Blue boxes are matched. Click an orange box to merge, split or remove it."</span>
                                                }.into_any(),
                                            }}
                                        </div>
                                    </>
                                }.into_any()
                            }
                            None => view! {
                                <button
                                    type="button"
                                    class=move || if dragging.get() { "am-sf-drop dragging" } else { "am-sf-drop" }
                                    disabled=move || busy.get() == Some("load")
                                    on:click=move |_| {
                                        if let Some(inp) = file_ref.get() {
                                            inp.click();
                                        }
                                    }
                                    on:dragover=move |ev: web_sys::DragEvent| {
                                        ev.prevent_default();
                                        ev.stop_propagation();
                                        dragging.set(true);
                                    }
                                    on:dragleave=move |ev: web_sys::DragEvent| {
                                        ev.stop_propagation();
                                        dragging.set(false);
                                    }
                                    on:drop=move |ev: web_sys::DragEvent| {
                                        ev.prevent_default();
                                        ev.stop_propagation();
                                        dragging.set(false);
                                        let mut out = Vec::new();
                                        if let Some(fl) = ev.data_transfer().and_then(|dt| dt.files()) {
                                            for i in 0..fl.length() {
                                                if let Some(f) = fl.get(i) {
                                                    out.push(f);
                                                }
                                            }
                                        }
                                        if !out.is_empty() {
                                            add_files(out);
                                        }
                                    }
                                >
                                    <Icon kind=IconKind::Upload size=22 />
                                    <strong>{move || if busy.get() == Some("load") { "Reading image…" } else { "Drop handwriting images here" }}</strong>
                                    <span>"or click to choose PNG, JPG, WEBP or SVG"</span>
                                </button>
                            }.into_any(),
                        }
                    }}
                </div>
            </div>

            {move || error.get().map(|e| view! {
                <p class="am-sf-status off" role="alert">
                    <Icon kind=IconKind::TriangleAlert size=14 />
                    {e}
                </p>
            })}

            <footer class="am-sf-foot">
                <label class="am-text-field am-sf-name">
                    <span>"Font name"</span>
                    <input
                        prop:value=move || font_name.get()
                        maxlength="40"
                        on:input=move |ev| font_name.set(event_target_value(&ev))
                    />
                </label>
                <p class="am-sf-coverage">
                    {move || {
                        let cov = covered_chars.get();
                        if cov.is_empty() {
                            return "No characters ready yet.".to_string();
                        }
                        let missing: Vec<String> = BASIC_SET
                            .chars()
                            .map(|c| c.to_string())
                            .filter(|s| !cov.contains(s))
                            .collect();
                        if missing.is_empty() {
                            format!("{} characters ready.", cov.len())
                        } else {
                            format!("{} characters ready. Missing (default font used): {}", cov.len(), missing.join(" "))
                        }
                    }}
                </p>
                <div class="am-sf-buttons">
                    <button
                        type="button"
                        class="btn secondary btn-sm"
                        disabled=move || covered_chars.get().is_empty() || busy.get().is_some() || samples.get().iter().any(|s| s.reading)
                        on:click=move |_| {
                            if let Some(built) = build_now() {
                                let raw = font_name.get_untracked();
                                let clean: String = raw
                                    .trim()
                                    .chars()
                                    .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
                                    .collect();
                                let stem = if clean.trim_matches('-').is_empty() { "my-handwriting" } else { clean.trim_matches('-') };
                                let _ = download_bytes(&built.bytes, "font/ttf", &format!("{stem}.ttf"));
                            }
                        }
                    >
                        <Icon kind=IconKind::Download size=14 />
                        "Download .ttf"
                    </button>
                    <button
                        type="button"
                        class="btn primary btn-sm"
                        disabled=move || covered_chars.get().is_empty() || busy.get().is_some() || samples.get().iter().any(|s| s.reading)
                        on:click=move |_| {
                            if let Some(built) = build_now() {
                                let nm = font_name.get_untracked().trim().to_string();
                                let label = if nm.is_empty() { "My handwriting".to_string() } else { nm };
                                on_create.run((label, built.bytes));
                            }
                        }
                    >
                        {move || if busy.get() == Some("build") { "Building…" } else { "Create font" }}
                    </button>
                </div>
            </footer>
        </Modal>
    }
}
