use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageEncoder, ImageFormat, RgbaImage};
use serde::{Deserialize, Serialize};
use std::io::Cursor;

struct PerfTimer {
    #[cfg(not(target_arch = "wasm32"))]
    started: std::time::Instant,
}

impl PerfTimer {
    fn start() -> Self {
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            started: std::time::Instant::now(),
        }
    }

    fn elapsed_ms(&self) -> u64 {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.started.elapsed().as_millis() as u64
        }
        #[cfg(target_arch = "wasm32")]
        {
            0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightAngleRotation {
    Deg0 = 0,
    Deg90 = 90,
    Deg180 = 180,
    Deg270 = 270,
}

impl RightAngleRotation {
    pub fn as_u16(self) -> u16 {
        self as u16
    }

    pub fn from_degrees(deg: i32) -> Self {
        match deg.rem_euclid(360) {
            90 => Self::Deg90,
            180 => Self::Deg180,
            270 => Self::Deg270,
            _ => Self::Deg0,
        }
    }

    pub fn is_sideways(self) -> bool {
        matches!(self, Self::Deg90 | Self::Deg270)
    }
}

impl Serialize for RightAngleRotation {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u16(self.as_u16())
    }
}

impl<'de> Deserialize<'de> for RightAngleRotation {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = i32::deserialize(deserializer)?;
        Ok(Self::from_degrees(v))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoundingBoxRoi {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
    pub coverage_ratio: f64,
    pub ink_density: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrientationVote {
    pub angle: RightAngleRotation,
    pub score: f64,
    pub source: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrientationAnalysisResult {
    pub detected_rotation: RightAngleRotation,
    pub confidence: f64,
    pub is_sideways: bool,
    pub text_axis: &'static str,
    pub horizontal_periodicity_score: f64,
    pub vertical_periodicity_score: f64,
    pub periodicity_ratio: f64,
    pub ascender_polarity_score: f64,
    pub roi: BoundingBoxRoi,
    pub reason: String,
    #[serde(skip_serializing)]
    pub corrected_buffer: Option<Vec<u8>>,
    pub votes: Vec<OrientationVote>,
    pub exif_applied: bool,
    pub ink_coverage: f64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectionalPrior {
    Notebook,
    Mirror,
}

#[derive(Debug, Clone)]
pub struct OrientationEngineOptions {
    pub return_rotated_buffer: bool,
    pub force_rotation: Option<RightAngleRotation>,
    pub min_confidence: f64,
    pub directional_prior: DirectionalPrior,
}

impl Default for OrientationEngineOptions {
    fn default() -> Self {
        Self {
            return_rotated_buffer: true,
            force_rotation: None,
            min_confidence: 0.3,
            directional_prior: DirectionalPrior::Notebook,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct ProjectionMetrics {
    pub row_energy: f64,
    pub col_energy: f64,
    pub periodicity_ratio: f64,
    pub row_peaks: usize,
    pub col_peaks: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct ComponentInfo {
    pub area: usize,
    pub box_rect: Rect,
}

#[derive(Debug, Clone, Copy)]
struct CandidateEval {
    rhythm: f64,
    polarity: f64,
    ltr_margin: f64,
    score: f64,
    bands: usize,
}

const TARGET_DIM: u32 = 840;
const MIN_ANALYSIS_DIM: usize = 80;
const MIN_ROI_INK_DENSITY: f64 = 0.018;
const MIN_ROI_COVERAGE: f64 = 0.012;

#[inline]
fn clamp_usize(v: isize, lo: usize, hi: usize) -> usize {
    if v < lo as isize {
        lo
    } else if v as usize > hi {
        hi
    } else {
        v as usize
    }
}

pub fn build_integral_image(gray: &[u8], w: usize, h: usize) -> Vec<f64> {
    let stride = w + 1;
    let mut integral = vec![0.0f64; stride * (h + 1)];
    for y in 0..h {
        let row_offset = y * w;
        let int_row = (y + 1) * stride;
        let int_prev = y * stride;
        let mut row_sum = 0.0f64;
        for x in 0..w {
            row_sum += gray[row_offset + x] as f64;
            integral[int_row + x + 1] = integral[int_prev + x + 1] + row_sum;
        }
    }
    integral
}

pub fn adaptive_ink_mask(gray: &[u8], w: usize, h: usize) -> (Vec<u8>, usize) {
    let integral = build_integral_image(gray, w, h);
    let win = 17usize.max(((w.min(h) as f64) * 0.045).round() as usize);
    let half = (win / 2) as isize;
    let stride = w + 1;
    let mut mask = vec![0u8; w * h];
    let mut ink_count = 0usize;

    for y in 0..h {
        let y0 = (y as isize - half).max(0) as usize;
        let y1 = ((y as isize + half + 1) as usize).min(h);
        let row_offset = y * w;
        for x in 0..w {
            let x0 = (x as isize - half).max(0) as usize;
            let x1 = ((x as isize + half + 1) as usize).min(w);
            let area = ((x1 - x0) * (y1 - y0)) as f64;
            let sum = integral[y1 * stride + x1]
                - integral[y0 * stride + x1]
                - integral[y1 * stride + x0]
                + integral[y0 * stride + x0];
            let local_mean = sum / area;
            let v = gray[row_offset + x];
            let drop = local_mean - (v as f64);
            let min_drop = (local_mean * 0.085).max(10.5);
            if local_mean >= 68.0 && drop >= min_drop && v < 242 {
                mask[row_offset + x] = 1;
                ink_count += 1;
            }
        }
    }
    (mask, ink_count)
}

pub fn remove_solid_bands(mask: &mut [u8], w: usize, h: usize) {
    let band_limit_w = ((w as f64) * 0.84).round() as usize;
    for y in 0..h {
        let row_offset = y * w;
        let count: usize = mask[row_offset..row_offset + w]
            .iter()
            .map(|&v| v as usize)
            .sum();
        if count > band_limit_w {
            mask[row_offset..row_offset + w].fill(0);
        }
    }
    let band_limit_h = ((h as f64) * 0.84).round() as usize;
    for x in 0..w {
        let mut count = 0usize;
        for y in 0..h {
            count += mask[y * w + x] as usize;
        }
        if count > band_limit_h {
            for y in 0..h {
                mask[y * w + x] = 0;
            }
        }
    }
}

fn filter_non_glyph_blobs(mask: &mut [u8], w: usize, h: usize) {
    let total = w * h;
    if total == 0 {
        return;
    }
    let mut visited = vec![false; total];
    let mut stack = Vec::with_capacity(512);
    let mut members = Vec::with_capacity(512);
    let max_stroke_minor = (((w.min(h) as f64) * 0.085).round() as usize).max(14);
    let max_frame_w = (w * 38) / 100;
    let max_frame_h = (h * 38) / 100;
    let long_rule = (w.max(h) * 55) / 100;

    for start in 0..total {
        if mask[start] == 0 || visited[start] {
            continue;
        }
        visited[start] = true;
        stack.clear();
        members.clear();
        stack.push(start);

        let mut min_x = w;
        let mut max_x = 0usize;
        let mut min_y = h;
        let mut max_y = 0usize;

        while let Some(idx) = stack.pop() {
            members.push(idx);
            let cy = idx / w;
            let cx = idx - cy * w;
            min_x = min_x.min(cx);
            max_x = max_x.max(cx);
            min_y = min_y.min(cy);
            max_y = max_y.max(cy);

            let y_lo = cy.saturating_sub(1);
            let y_hi = (cy + 1).min(h - 1);
            let x_lo = cx.saturating_sub(1);
            let x_hi = (cx + 1).min(w - 1);
            for ny in y_lo..=y_hi {
                let row = ny * w;
                for nx in x_lo..=x_hi {
                    let n_idx = row + nx;
                    if mask[n_idx] == 1 && !visited[n_idx] {
                        visited[n_idx] = true;
                        stack.push(n_idx);
                    }
                }
            }
        }

        let area = members.len();
        let bw = max_x - min_x + 1;
        let bh = max_y - min_y + 1;
        let minor = bw.min(bh);
        let major = bw.max(bh);
        let fill = (area as f64) / ((bw * bh).max(1) as f64);

        let is_speck = area < 3;
        let is_huge_frame = bw > max_frame_w && bh > max_frame_h;
        let is_thick_blob = minor > max_stroke_minor && fill > 0.30;
        let is_long_border_line = major > long_rule && minor <= 5;

        if is_speck || is_huge_frame || is_thick_blob || is_long_border_line {
            for &idx in &members {
                mask[idx] = 0;
            }
        }
    }
}

pub fn suppress_ruling_lines(ink_mask: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut clean_mask = ink_mask.to_vec();
    let min_line_len_h = 20usize.max(((width as f64) * 0.12).round() as usize);
    let min_line_len_v = 20usize.max(((height as f64) * 0.12).round() as usize);

    for y in 0..height {
        let row_offset = y * width;
        let mut run_start: Option<usize> = None;
        for x in 0..=width {
            let on = x < width && ink_mask[row_offset + x] == 1;
            if on && run_start.is_none() {
                run_start = Some(x);
            } else if !on {
                if let Some(start) = run_start {
                    let run_len = x - start;
                    if run_len >= min_line_len_h {
                        let mut is_thin = true;
                        if y > 2 && y + 3 < height {
                            let mut thick_count = 0usize;
                            let mut sampled = 0usize;
                            let mut k = start;
                            while k < x {
                                sampled += 1;
                                if ink_mask[(y - 2) * width + k] == 1
                                    && ink_mask[(y + 2) * width + k] == 1
                                {
                                    thick_count += 1;
                                }
                                k += 5;
                            }
                            if sampled > 0 && (thick_count as f64) > (sampled as f64) * 0.25 {
                                is_thin = false;
                            }
                        }
                        if is_thin {
                            clean_mask[row_offset + start..row_offset + x].fill(0);
                        }
                    }
                    run_start = None;
                }
            }
        }
    }

    for x in 0..width {
        let mut run_start: Option<usize> = None;
        for y in 0..=height {
            let on = y < height && ink_mask[y * width + x] == 1;
            if on && run_start.is_none() {
                run_start = Some(y);
            } else if !on {
                if let Some(start) = run_start {
                    let run_len = y - start;
                    if run_len >= min_line_len_v {
                        let mut is_thin = true;
                        if x > 2 && x + 3 < width {
                            let mut thick_count = 0usize;
                            let mut sampled = 0usize;
                            let mut k = start;
                            while k < y {
                                sampled += 1;
                                if ink_mask[k * width + x - 2] == 1
                                    && ink_mask[k * width + x + 2] == 1
                                {
                                    thick_count += 1;
                                }
                                k += 5;
                            }
                            if sampled > 0 && (thick_count as f64) > (sampled as f64) * 0.25 {
                                is_thin = false;
                            }
                        }
                        if is_thin {
                            for k in start..y {
                                clean_mask[k * width + x] = 0;
                            }
                        }
                    }
                    run_start = None;
                }
            }
        }
    }

    clean_mask
}

pub fn dilate_mask(mask: &[u8], w: usize, h: usize, radius_x: usize, radius_y: usize) -> Vec<u8> {
    let mut tmp = vec![0u8; w * h];
    for y in 0..h {
        let row_offset = y * w;
        for x in 0..w {
            let x0 = x.saturating_sub(radius_x);
            let x1 = (x + radius_x).min(w.saturating_sub(1));
            let mut v = 0u8;
            for k in x0..=x1 {
                if mask[row_offset + k] == 1 {
                    v = 1;
                    break;
                }
            }
            tmp[row_offset + x] = v;
        }
    }

    let mut out = vec![0u8; w * h];
    for y in 0..h {
        let y0 = y.saturating_sub(radius_y);
        let y1 = (y + radius_y).min(h.saturating_sub(1));
        let row_offset = y * w;
        for x in 0..w {
            let mut v = 0u8;
            for k in y0..=y1 {
                if tmp[k * w + x] == 1 {
                    v = 1;
                    break;
                }
            }
            out[row_offset + x] = v;
        }
    }
    out
}

pub fn find_content_block_components(dilated: &[u8], w: usize, h: usize) -> Vec<ComponentInfo> {
    let total = w * h;
    let mut visited = vec![false; total];
    let mut stack = Vec::with_capacity(1024);
    let mut components = Vec::new();

    for start in 0..total {
        if dilated[start] == 0 || visited[start] {
            continue;
        }
        visited[start] = true;
        stack.push(start);

        let mut area = 0usize;
        let mut min_x = w;
        let mut max_x = 0usize;
        let mut min_y = h;
        let mut max_y = 0usize;

        while let Some(idx) = stack.pop() {
            let cy = idx / w;
            let cx = idx - cy * w;
            area += 1;
            min_x = min_x.min(cx);
            max_x = max_x.max(cx);
            min_y = min_y.min(cy);
            max_y = max_y.max(cy);

            let y_lo = cy.saturating_sub(1);
            let y_hi = (cy + 1).min(h - 1);
            let x_lo = cx.saturating_sub(1);
            let x_hi = (cx + 1).min(w - 1);
            for ny in y_lo..=y_hi {
                for nx in x_lo..=x_hi {
                    let n_idx = ny * w + nx;
                    if dilated[n_idx] == 1 && !visited[n_idx] {
                        visited[n_idx] = true;
                        stack.push(n_idx);
                    }
                }
            }
        }

        components.push(ComponentInfo {
            area,
            box_rect: Rect {
                x: min_x,
                y: min_y,
                w: max_x - min_x + 1,
                h: max_y - min_y + 1,
            },
        });
    }

    components.sort_by(|a, b| b.area.cmp(&a.area));
    components
}

pub fn tighten_box_to_ink(mask: &[u8], w: usize, h: usize, box_rect: Rect) -> Rect {
    let x0 = box_rect.x.min(w.saturating_sub(1));
    let y0 = box_rect.y.min(h.saturating_sub(1));
    let bw = box_rect.w.clamp(1, w - x0);
    let bh = box_rect.h.clamp(1, h - y0);

    let mut top: Option<usize> = None;
    let mut bottom = 0usize;
    let mut left = bw;
    let mut right: Option<usize> = None;

    for y in 0..bh {
        let row_offset = (y0 + y) * w;
        let mut row_has = false;
        let mut r_min = bw;
        let mut r_max = 0usize;
        for x in 0..bw {
            if mask[row_offset + x0 + x] == 1 {
                row_has = true;
                r_min = r_min.min(x);
                r_max = r_max.max(x);
            }
        }
        if row_has {
            if top.is_none() {
                top = Some(y);
            }
            bottom = y;
            left = left.min(r_min);
            right = Some(right.map_or(r_max, |prev| prev.max(r_max)));
        }
    }

    let (Some(top), Some(right)) = (top, right) else {
        return Rect { x: x0, y: y0, w: bw, h: bh };
    };

    let pad = 2isize;
    let nx = clamp_usize(x0 as isize + left as isize - pad, 0, w - 1);
    let ny = clamp_usize(y0 as isize + top as isize - pad, 0, h - 1);
    let nw = clamp_usize((right - left + 1) as isize + pad * 2, 1, w - nx);
    let nh = clamp_usize((bottom - top + 1) as isize + pad * 2, 1, h - ny);
    Rect { x: nx, y: ny, w: nw, h: nh }
}

fn count_ink_in_box(mask: &[u8], w: usize, h: usize, box_rect: Rect) -> usize {
    let x0 = box_rect.x.min(w.saturating_sub(1));
    let y0 = box_rect.y.min(h.saturating_sub(1));
    let bw = box_rect.w.min(w - x0);
    let bh = box_rect.h.min(h - y0);
    let mut count = 0usize;
    for y in 0..bh {
        let row_offset = (y0 + y) * w + x0;
        for x in 0..bw {
            count += mask[row_offset + x] as usize;
        }
    }
    count
}

pub fn detect_text_cluster_roi(
    clean_mask: &[u8],
    width: usize,
    height: usize,
) -> (BoundingBoxRoi, bool) {
    let total_pixels = (width * height).max(1) as f64;
    let radius = (((width.min(height) as f64) * 0.028).round() as usize).clamp(5, 22);
    let dilated = dilate_mask(clean_mask, width, height, radius, radius);
    let components = find_content_block_components(&dilated, width, height);

    let min_comp_area = ((total_pixels * 0.0025) as usize).max(24);
    let mut valid_blocks: Vec<(Rect, f64)> = Vec::new();
    for comp in components
        .into_iter()
        .filter(|c| c.area >= min_comp_area)
        .take(16)
    {
        let tightened = tighten_box_to_ink(clean_mask, width, height, comp.box_rect);
        let box_area = (tightened.w * tightened.h).max(1) as f64;
        let ink = count_ink_in_box(clean_mask, width, height, tightened) as f64;
        let ink_density = ink / box_area;
        if ink >= 24.0 && ink_density >= MIN_ROI_INK_DENSITY {
            valid_blocks.push((tightened, ink));
        }
    }

    if let Some(max_ink) = valid_blocks
        .iter()
        .map(|(_, ink)| *ink)
        .fold(None::<f64>, |acc, v| Some(acc.map_or(v, |p| p.max(v))))
    {
        let keep_floor = (max_ink * 0.06).max(24.0);
        let mut u_x0 = width;
        let mut u_y0 = height;
        let mut u_x1 = 0usize;
        let mut u_y1 = 0usize;
        for (r, ink) in &valid_blocks {
            if *ink >= keep_floor {
                u_x0 = u_x0.min(r.x);
                u_y0 = u_y0.min(r.y);
                u_x1 = u_x1.max(r.x + r.w);
                u_y1 = u_y1.max(r.y + r.h);
            }
        }
        if u_x1 > u_x0 && u_y1 > u_y0 {
            let union_rect = tighten_box_to_ink(
                clean_mask,
                width,
                height,
                Rect {
                    x: u_x0,
                    y: u_y0,
                    w: u_x1 - u_x0,
                    h: u_y1 - u_y0,
                },
            );
            let box_area = (union_rect.w * union_rect.h).max(1) as f64;
            if box_area >= total_pixels * MIN_ROI_COVERAGE {
                let ink = count_ink_in_box(clean_mask, width, height, union_rect) as f64;
                return (
                    BoundingBoxRoi {
                        x: union_rect.x,
                        y: union_rect.y,
                        width: union_rect.w,
                        height: union_rect.h,
                        coverage_ratio: box_area / total_pixels,
                        ink_density: ink / box_area,
                    },
                    false,
                );
            }
        }
    }

    let margin_x = ((width as f64) * 0.04).round() as usize;
    let margin_y = ((height as f64) * 0.04).round() as usize;
    let fallback_box = Rect {
        x: margin_x,
        y: margin_y,
        w: width.saturating_sub(margin_x * 2).max(1),
        h: height.saturating_sub(margin_y * 2).max(1),
    };
    let ink = count_ink_in_box(clean_mask, width, height, fallback_box) as f64;
    let area = (fallback_box.w * fallback_box.h) as f64;
    (
        BoundingBoxRoi {
            x: fallback_box.x,
            y: fallback_box.y,
            width: fallback_box.w,
            height: fallback_box.h,
            coverage_ratio: area / total_pixels,
            ink_density: ink / area,
        },
        true,
    )
}

fn smooth_profile(profile: &mut [f32]) {
    let n = profile.len();
    if n < 5 {
        return;
    }
    let radius = 1usize.max(((n as f64) * 0.008).round() as usize);
    let mut prefix = vec![0.0f64; n + 1];
    for i in 0..n {
        prefix[i + 1] = prefix[i] + profile[i] as f64;
    }
    for i in 0..n {
        let a = i.saturating_sub(radius);
        let b = (i + radius + 1).min(n);
        profile[i] = ((prefix[b] - prefix[a]) / ((b - a) as f64)) as f32;
    }
}

fn count_peaks(profile: &[f32], mean: f64) -> usize {
    let n = profile.len();
    let win = 2usize.max(((n as f64) * 0.015).round() as usize);
    let high = (mean * 1.25) as f32;
    let mut peaks = 0usize;
    for i in 0..n {
        let v = profile[i];
        if v <= high {
            continue;
        }
        let lo = i.saturating_sub(win);
        let hi = (i + win).min(n - 1);
        let is_max = profile[lo..=hi].iter().all(|&other| other <= v);
        if is_max {
            peaks += 1;
        }
    }
    peaks
}

pub fn analyze_roi_projections(
    mask: &[u8],
    width: usize,
    height: usize,
    roi: &BoundingBoxRoi,
) -> ProjectionMetrics {
    let rx = roi.x.min(width.saturating_sub(1));
    let ry = roi.y.min(height.saturating_sub(1));
    let rw = roi.width.clamp(1, width - rx);
    let rh = roi.height.clamp(1, height - ry);

    let mut row_proj = vec![0.0f32; rh];
    for y in 0..rh {
        let row_offset = (ry + y) * width + rx;
        let sum: u32 = mask[row_offset..row_offset + rw]
            .iter()
            .map(|&v| v as u32)
            .sum();
        row_proj[y] = (sum as f32) / (rw as f32);
    }

    let mut col_proj = vec![0.0f32; rw];
    for x in 0..rw {
        let mut sum = 0u32;
        for y in 0..rh {
            sum += mask[(ry + y) * width + rx + x] as u32;
        }
        col_proj[x] = (sum as f32) / (rh as f32);
    }

    smooth_profile(&mut row_proj);
    smooth_profile(&mut col_proj);

    let energy_of = |proj: &[f32]| -> (f64, usize) {
        let n = proj.len();
        if n < 8 {
            return (0.0, 0);
        }
        let mean: f64 = proj.iter().map(|&v| v as f64).sum::<f64>() / (n as f64);
        if mean < 1e-4 {
            return (0.0, 0);
        }
        let variance: f64 = proj
            .iter()
            .map(|&v| {
                let d = (v as f64) - mean;
                d * d
            })
            .sum::<f64>()
            / (n as f64);
        let norm_var = variance / (mean * mean);
        let peaks = count_peaks(proj, mean);
        let energy = norm_var.sqrt() * (peaks.min(16) as f64);
        (energy, peaks)
    };

    let (row_energy, row_peaks) = energy_of(&row_proj);
    let (col_energy, col_peaks) = energy_of(&col_proj);
    ProjectionMetrics {
        row_energy,
        col_energy,
        periodicity_ratio: (row_energy + 1e-6) / (col_energy + 1e-6),
        row_peaks,
        col_peaks,
    }
}

fn extract_single_line_bands(
    proj: &[f32],
    gap_threshold: f32,
    max_band_len: usize,
) -> Vec<(usize, usize)> {
    let n = proj.len();
    let mut raw_runs = Vec::new();
    let mut i = 0usize;
    while i < n {
        if proj[i] <= gap_threshold {
            i += 1;
            continue;
        }
        let start = i;
        while i < n && proj[i] > gap_threshold {
            i += 1;
        }
        raw_runs.push((start, i));
    }

    let mut out = Vec::new();
    let mut queue = raw_runs;
    while let Some((start, end)) = queue.pop() {
        let len = end.saturating_sub(start);
        if len < 4 {
            continue;
        }
        if len >= 10 {
            let mut best_valley: Option<(usize, f32)> = None;
            for v in (start + 4)..=(end - 5) {
                let pv = proj[v];
                if pv > proj[v - 1] || pv > proj[v + 1] {
                    continue;
                }
                let left_max = proj[start..v].iter().copied().fold(0.0f32, f32::max);
                let right_max = proj[(v + 1)..end].iter().copied().fold(0.0f32, f32::max);
                let min_peak = left_max.min(right_max);
                if min_peak > gap_threshold * 1.6 && pv < min_peak * 0.38 {
                    let ratio = pv / min_peak;
                    if best_valley.map_or(true, |(_, br)| ratio < br) {
                        best_valley = Some((v, ratio));
                    }
                }
            }
            if let Some((v_idx, _)) = best_valley {
                queue.push((v_idx + 1, end));
                queue.push((start, v_idx));
                continue;
            }
        }
        if len <= max_band_len {
            out.push((start, end));
        }
    }
    out.sort_by_key(|&(s, _)| s);
    out
}

fn measure_band_asymmetry(
    proj: &[f32],
    strip_size: usize,
    max_band_len: usize,
) -> (f64, f64, usize) {
    let gap_threshold = (1.5f32).max((strip_size as f32) * 0.025);
    let bands_vec = extract_single_line_bands(proj, gap_threshold, max_band_len);
    let mut upper = 0.0f64;
    let mut lower = 0.0f64;
    let mut bands = 0usize;

    for (start, end) in bands_vec {
        let mut peak = 0.0f32;
        let mut band_ink = 0.0f64;
        for &v in &proj[start..end] {
            band_ink += v as f64;
            if v > peak {
                peak = v;
            }
        }
        if band_ink < (strip_size as f64) * 0.22 || peak <= gap_threshold {
            continue;
        }
        let core_threshold = peak * 0.46;
        let Some(rel_first) = proj[start..end].iter().position(|&v| v >= core_threshold) else {
            continue;
        };
        let Some(rel_last) = proj[start..end].iter().rposition(|&v| v >= core_threshold) else {
            continue;
        };
        let core_start = start + rel_first;
        let core_end = start + rel_last;
        for &v in &proj[start..core_start] {
            upper += v as f64;
        }
        for &v in &proj[(core_end + 1)..end] {
            lower += v as f64;
        }
        bands += 1;
    }

    (upper, lower, bands)
}

pub fn compute_roi_ascender_polarity(
    mask: &[u8],
    width: usize,
    height: usize,
    roi: &BoundingBoxRoi,
    horizontal_axis: bool,
) -> (f64, usize) {
    let rx = roi.x.min(width.saturating_sub(1));
    let ry = roi.y.min(height.saturating_sub(1));
    let rw = roi.width.clamp(1, width - rx);
    let rh = roi.height.clamp(1, height - ry);

    let mut upper_total = 0.0f64;
    let mut lower_total = 0.0f64;
    let mut col_asc_total = 0.0f64;
    let mut col_desc_total = 0.0f64;
    let mut bands = 0usize;

    if horizontal_axis {
        // Use narrower strips (~36px) so slightly sloped/wavy handwritten lines do not smear
        // out vertical ascender/descender asymmetry across the strip width.
        let strip_count = (((rw as f64) / 36.0).round() as usize).clamp(2, 20);
        let strip_w = rw / strip_count;
        if strip_w < 16 {
            return (0.0, 0);
        }
        let max_band_h = (((rh.min(rw) as f64) * 0.085).round() as usize).clamp(12, 42);
        let gap_threshold = (1.2f32).max((strip_w as f32) * 0.025);
        let solid_rule_limit = ((strip_w as f32) * 0.72).max(12.0);
        let mut col_samples: Vec<(usize, usize, usize)> = Vec::with_capacity(strip_w);
        let mut half_buf: Vec<usize> = Vec::with_capacity(strip_w);

        for s in 0..strip_count {
            let sx = rx + s * strip_w;
            let mut proj = vec![0.0f32; rh];
            let mut is_rule_row = vec![false; rh];
            for y in 0..rh {
                let row_offset = (ry + y) * width + sx;
                let sum: u32 = mask[row_offset..row_offset + strip_w]
                    .iter()
                    .map(|&v| v as u32)
                    .sum();
                let sf = sum as f32;
                if sf >= solid_rule_limit {
                    // Exclude solid underlines and diagram box edges that invert ascender cues.
                    is_rule_row[y] = true;
                    proj[y] = 0.0;
                } else {
                    proj[y] = sf;
                }
            }
            let (u, l, b) = measure_band_asymmetry(&proj, strip_w, max_band_h);
            upper_total += u;
            lower_total += l;
            bands += b;

            let line_bands = extract_single_line_bands(&proj, gap_threshold, max_band_h);
            for (start, end) in line_bands {
                // Require multiple horizontal stroke crossings so diagram lines/boxes are skipped.
                let mut max_transitions = 0usize;
                let mid = (start + end) / 2;
                for &ty in &[start + (end - start) / 3, mid, start + ((end - start) * 2) / 3] {
                    if ty >= end || is_rule_row[ty] {
                        continue;
                    }
                    let row_offset = (ry + ty) * width + sx;
                    let mut tr = 0usize;
                    let mut prev = 0u8;
                    for dx in 0..strip_w {
                        let cur = mask[row_offset + dx];
                        if cur == 1 && prev == 0 {
                            tr += 1;
                        }
                        prev = cur;
                    }
                    if tr > max_transitions {
                        max_transitions = tr;
                    }
                }
                if max_transitions < 3 {
                    continue;
                }

                col_samples.clear();
                for dx in 0..strip_w {
                    let col_x = sx + dx;
                    let mut first_y: Option<usize> = None;
                    let mut last_y = 0usize;
                    for y in start..end {
                        if !is_rule_row[y] && mask[(ry + y) * width + col_x] == 1 {
                            if first_y.is_none() {
                                first_y = Some(y);
                            }
                            last_y = y;
                        }
                    }
                    if let Some(fy) = first_y {
                        col_samples.push((dx, fy, last_y));
                    }
                }
                if col_samples.len() >= 8 {
                    // Detrend linear line slope across the strip using left-half vs right-half
                    // medians so slanted handwriting still yields accurate ascenders vs descenders.
                    let half = col_samples.len() / 2;
                    let lx = col_samples[half / 2].0 as f64;
                    let rx_pos = col_samples[half + (col_samples.len() - half) / 2].0 as f64;
                    let dx_span = (rx_pos - lx).max(1.0);

                    half_buf.clear();
                    half_buf.extend(col_samples[..half].iter().map(|&(_, fy, _)| fy));
                    half_buf.sort_unstable();
                    let l_top = half_buf[half_buf.len() / 2] as f64;

                    half_buf.clear();
                    half_buf.extend(col_samples[half..].iter().map(|&(_, fy, _)| fy));
                    half_buf.sort_unstable();
                    let r_top = half_buf[half_buf.len() / 2] as f64;

                    half_buf.clear();
                    half_buf.extend(col_samples[..half].iter().map(|&(_, _, ly)| ly));
                    half_buf.sort_unstable();
                    let l_bot = half_buf[half_buf.len() / 2] as f64;

                    half_buf.clear();
                    half_buf.extend(col_samples[half..].iter().map(|&(_, _, ly)| ly));
                    half_buf.sort_unstable();
                    let r_bot = half_buf[half_buf.len() / 2] as f64;

                    let top_slope = (r_top - l_top) / dx_span;
                    let bot_slope = (r_bot - l_bot) / dx_span;
                    let mut asc = 0.0f64;
                    let mut desc = 0.0f64;
                    for &(dx, fy, ly) in &col_samples {
                        let t_exp = l_top + top_slope * ((dx as f64) - lx);
                        let b_exp = l_bot + bot_slope * ((dx as f64) - lx);
                        if t_exp - (fy as f64) >= 1.5 {
                            asc += 1.0;
                        }
                        if (ly as f64) - b_exp >= 1.5 {
                            desc += 1.0;
                        }
                    }
                    col_asc_total += asc;
                    col_desc_total += desc;
                }
            }
        }
    } else {
        let strip_count = (((rh as f64) / 56.0).round() as usize).clamp(1, 12);
        let strip_h = rh / strip_count;
        if strip_h < 20 {
            return (0.0, 0);
        }
        let max_band_w = (((rw.min(rh) as f64) * 0.085).round() as usize).clamp(12, 42);
        for s in 0..strip_count {
            let sy = ry + s * strip_h;
            let mut proj = vec![0.0f32; rw];
            for x in 0..rw {
                let mut sum = 0u32;
                for y in 0..strip_h {
                    sum += mask[(sy + y) * width + rx + x] as u32;
                }
                proj[x] = sum as f32;
            }
            let (u, l, b) = measure_band_asymmetry(&proj, strip_h, max_band_w);
            upper_total += u;
            lower_total += l;
            bands += b;
        }
    }

    if bands < 2 {
        return (0.0, bands);
    }
    let tail_pol = if upper_total + lower_total > 1e-4 {
        (upper_total - lower_total) / (upper_total + lower_total)
    } else {
        0.0
    };
    if horizontal_axis && col_asc_total + col_desc_total >= 4.0 {
        let col_pol = (col_asc_total - col_desc_total) / (col_asc_total + col_desc_total);
        (0.5 * tail_pol + 0.5 * col_pol, bands)
    } else {
        (tail_pol, bands)
    }
}

fn find_dominant_text_column(
    mask: &[u8],
    width: usize,
    rx: usize,
    ry: usize,
    rw: usize,
    rh: usize,
) -> (usize, usize) {
    let mut col_proj = vec![0.0f32; rw];
    for y in 0..rh {
        let row_offset = (ry + y) * width + rx;
        for x in 0..rw {
            col_proj[x] += mask[row_offset + x] as f32;
        }
    }
    let total: f64 = col_proj.iter().map(|&v| v as f64).sum();
    if total < 1.0 {
        return (rx, rw);
    }

    let r = 2usize.max(((rw as f64) * 0.006).round() as usize);
    let mut smoothed = vec![0.0f32; rw];
    for x in 0..rw {
        let lo = x.saturating_sub(r);
        let hi = (x + r).min(rw - 1);
        let sum: f32 = col_proj[lo..=hi].iter().sum();
        smoothed[x] = sum / ((hi - lo + 1) as f32);
    }

    let mean = total / (rw as f64);
    let gutter_level = (mean * 0.18) as f32;
    let min_gutter = 6usize.max(((rw as f64) * 0.03).round() as usize);

    let mut blocks: Vec<(usize, usize, f64)> = Vec::new();
    let mut push_block = |x0: usize, x1: usize| {
        if x1 > x0 {
            let ink: f64 = col_proj[x0..x1].iter().map(|&v| v as f64).sum();
            blocks.push((x0, x1, ink));
        }
    };

    let mut block_start = 0usize;
    let mut x = 0usize;
    while x < rw {
        if smoothed[x] > gutter_level {
            x += 1;
            continue;
        }
        let gap_start = x;
        while x < rw && smoothed[x] <= gutter_level {
            x += 1;
        }
        if x - gap_start >= min_gutter {
            push_block(block_start, gap_start);
            block_start = x;
        }
    }
    push_block(block_start, rw);

    let best = blocks
        .into_iter()
        .filter(|(x0, x1, _)| ((*x1 - *x0) as f64) >= (rw as f64) * 0.2)
        .max_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));

    match best {
        Some((x0, x1, ink)) if ink >= total * 0.35 => (rx + x0, x1 - x0),
        _ => (rx, rw),
    }
}

fn compute_column_ltr_margin(
    mask: &[u8],
    width: usize,
    rx: usize,
    ry: usize,
    rw: usize,
    rh: usize,
) -> (f64, usize) {
    if rw < 50 || rh < 50 {
        return (0.0, 0);
    }

    let mut row_proj = vec![0.0f32; rh];
    for y in 0..rh {
        let row_offset = (ry + y) * width + rx;
        let sum: u32 = mask[row_offset..row_offset + rw]
            .iter()
            .map(|&v| v as u32)
            .sum();
        row_proj[y] = sum as f32;
    }
    smooth_profile(&mut row_proj);

    let gap_threshold = (2.0f32).max((rw as f32) * 0.02);
    let max_band_h = (((rh.min(rw) as f64) * 0.085).round() as usize).clamp(12, 42);
    let line_bands = extract_single_line_bands(&row_proj, gap_threshold, max_band_h);
    let mut starts = Vec::new();
    let mut ends = Vec::new();
    let mut col_ink = vec![0u16; rw];

    for (start, end) in line_bands {
        col_ink.fill(0);
        for y in start..end {
            let row_offset = (ry + y) * width + rx;
            for x in 0..rw {
                col_ink[x] += mask[row_offset + x] as u16;
            }
        }
        // Count horizontal ink runs to skip solid diagram boxes/lines while keeping real text lines.
        let mut transitions = 0usize;
        let mut in_run = false;
        for &c in &col_ink {
            if c > 0 {
                if !in_run {
                    transitions += 1;
                    in_run = true;
                }
            } else {
                in_run = false;
            }
        }
        if transitions < 3 {
            continue;
        }

        // Ignore isolated 1px edge specks when locating the text line's left/right extent.
        let mut s_x: Option<usize> = None;
        let mut e_x: Option<usize> = None;
        for x in 0..rw {
            let local = col_ink[x] + if x + 1 < rw { col_ink[x + 1] } else { 0 };
            if local >= 2 {
                if s_x.is_none() {
                    s_x = Some(x);
                }
                e_x = Some(x);
            }
        }
        let (Some(sx), Some(ex)) = (s_x, e_x) else {
            continue;
        };
        if ((ex - sx) as f64) < (rw as f64) * 0.14 {
            continue;
        }
        starts.push(sx as f64);
        ends.push(ex as f64);
    }

    let count = starts.len();
    if count < 3 {
        return (0.0, count);
    }

    let norm_span = ((rw as f64) * 0.12).max(6.0);
    let mut pair_acc = 0.0f64;
    for k in 1..count {
        let ds = (starts[k] - starts[k - 1]).abs();
        let de = (ends[k] - ends[k - 1]).abs();
        pair_acc += ((de - ds) / norm_span).clamp(-1.0, 1.0);
    }
    let pair_score = pair_acc / ((count - 1) as f64);

    let mut s_sorted = starts.clone();
    let mut e_sorted = ends.clone();
    s_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    e_sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let q_idx = count / 5;
    let left_anchor = s_sorted[q_idx];
    let right_anchor = e_sorted[count - 1 - q_idx];
    let tol = ((rw as f64) * 0.042).max(4.0);
    // Count lines exclusively flush-left vs exclusively flush-right so full-width lines
    // touching both margins (or mixed diagram+text rows) do not dilute directional alignment.
    let mut left_only = 0.0f64;
    let mut right_only = 0.0f64;
    for k in 0..count {
        let is_l = (starts[k] - left_anchor).abs() <= tol;
        let is_r = (ends[k] - right_anchor).abs() <= tol;
        if is_l && !is_r {
            left_only += 1.0;
        } else if is_r && !is_l {
            right_only += 1.0;
        }
    }
    let flush_score = if left_only + right_only > 0.0 {
        (left_only - right_only) / (left_only + right_only)
    } else {
        0.0
    };

    (0.45 * pair_score + 0.55 * flush_score, count)
}

pub fn compute_roi_ltr_margin_score(
    mask: &[u8],
    width: usize,
    height: usize,
    roi: &BoundingBoxRoi,
) -> f64 {
    let roi_x = roi.x.min(width.saturating_sub(1));
    let ry = roi.y.min(height.saturating_sub(1));
    let roi_w = roi.width.clamp(1, width - roi_x);
    let rh = roi.height.clamp(1, height - ry);
    if roi_w < 60 || rh < 60 {
        return 0.0;
    }

    let (rx, rw) = find_dominant_text_column(mask, width, roi_x, ry, roi_w, rh);
    // On wide 2-page notebook spreads where spine shadow prevents automatic gutter splitting,
    // evaluate each page half independently (excluding a narrow spine band) and weight by line count.
    if (roi_w as f64) > (rh as f64) * 1.15 && (rw as f64) > (roi_w as f64) * 0.72 {
        let mid_lo = (roi_w * 40) / 100;
        let mid_hi = ((roi_w * 60) / 100).max(mid_lo + 1).min(roi_w);
        let mut best_x = roi_w / 2;
        let mut min_col_ink = usize::MAX;
        for x in mid_lo..mid_hi {
            let mut sum = 0usize;
            for y in 0..rh {
                sum += mask[(ry + y) * width + roi_x + x] as usize;
            }
            if sum < min_col_ink {
                min_col_ink = sum;
                best_x = x;
            }
        }
        let spine_pad = ((roi_w as f64) * 0.025).round() as usize;
        let left_w = best_x.saturating_sub(spine_pad);
        let right_off = (best_x + spine_pad).min(roi_w);
        let right_w = roi_w.saturating_sub(right_off);
        let (l_score, l_cnt) = compute_column_ltr_margin(mask, width, roi_x, ry, left_w, rh);
        let (r_score, r_cnt) =
            compute_column_ltr_margin(mask, width, roi_x + right_off, ry, right_w, rh);
        let l_wt = if l_cnt >= 3 { l_cnt as f64 } else { 0.0 };
        let r_wt = if r_cnt >= 3 { r_cnt as f64 } else { 0.0 };
        if l_wt + r_wt > 0.0 {
            return (l_score * l_wt + r_score * r_wt) / (l_wt + r_wt);
        }
    }

    compute_column_ltr_margin(mask, width, rx, ry, rw, rh).0
}

pub fn rotate_mask_90(
    mask: &[u8],
    w: usize,
    h: usize,
    quarter_turns: i32,
) -> (Vec<u8>, usize, usize) {
    let t = quarter_turns.rem_euclid(4);
    if t == 0 {
        return (mask.to_vec(), w, h);
    }
    let dw = if t % 2 == 0 { w } else { h };
    let dh = if t % 2 == 0 { h } else { w };
    let mut out = vec![0u8; dw * dh];
    for y in 0..h {
        let row_offset = y * w;
        for x in 0..w {
            if mask[row_offset + x] == 0 {
                continue;
            }
            let (dx, dy) = match t {
                1 => (h - 1 - y, x),
                2 => (w - 1 - x, h - 1 - y),
                _ => (y, w - 1 - x),
            };
            out[dy * dw + dx] = 1;
        }
    }
    (out, dw, dh)
}

pub fn map_rect_90(rect: Rect, w: usize, h: usize, quarter_turns: i32) -> Rect {
    let t = quarter_turns.rem_euclid(4);
    match t {
        0 => rect,
        1 => Rect {
            x: h.saturating_sub(rect.y + rect.h),
            y: rect.x,
            w: rect.h,
            h: rect.w,
        },
        2 => Rect {
            x: w.saturating_sub(rect.x + rect.w),
            y: h.saturating_sub(rect.y + rect.h),
            w: rect.w,
            h: rect.h,
        },
        _ => Rect {
            x: rect.y,
            y: w.saturating_sub(rect.x + rect.w),
            w: rect.h,
            h: rect.w,
        },
    }
}

fn evaluate_upright_candidate(
    clean_mask: &[u8],
    w: usize,
    h: usize,
    roi: &BoundingBoxRoi,
    quarter_turns: i32,
) -> CandidateEval {
    let (rot_mask, rw, rh) = rotate_mask_90(clean_mask, w, h, quarter_turns);
    let mapped = map_rect_90(
        Rect {
            x: roi.x,
            y: roi.y,
            w: roi.width,
            h: roi.height,
        },
        w,
        h,
        quarter_turns,
    );
    let mapped_roi = BoundingBoxRoi {
        x: mapped.x.min(rw.saturating_sub(1)),
        y: mapped.y.min(rh.saturating_sub(1)),
        width: mapped.w.clamp(1, rw),
        height: mapped.h.clamp(1, rh),
        coverage_ratio: roi.coverage_ratio,
        ink_density: roi.ink_density,
    };

    let metrics = analyze_roi_projections(&rot_mask, rw, rh, &mapped_roi);
    let rhythm = metrics.row_energy / (metrics.row_energy + metrics.col_energy + 1e-9);
    let (polarity, bands) = compute_roi_ascender_polarity(&rot_mask, rw, rh, &mapped_roi, true);
    let ltr_margin = compute_roi_ltr_margin_score(&rot_mask, rw, rh, &mapped_roi);
    let score = 0.25 * rhythm + 0.4 * polarity + 0.35 * ltr_margin;
    CandidateEval {
        rhythm,
        polarity,
        ltr_margin,
        score,
        bands,
    }
}

fn directional_score(c: &CandidateEval) -> f64 {
    let disagree = c.polarity * c.ltr_margin < 0.0;
    let ltr_weight = if disagree && c.polarity.abs() >= 0.15 {
        0.1
    } else {
        0.4
    };
    0.6 * c.polarity + ltr_weight * c.ltr_margin
}

fn compute_word_smear_axis_margin(
    clean_mask: &[u8],
    w: usize,
    h: usize,
    roi: &BoundingBoxRoi,
) -> f64 {
    let rx = roi.x.min(w.saturating_sub(1));
    let ry = roi.y.min(h.saturating_sub(1));
    let rw = roi.width.clamp(1, w - rx);
    let rh = roi.height.clamp(1, h - ry);
    if rw < 24 || rh < 24 {
        return 0.0;
    }

    let mut sub = vec![0u8; rw * rh];
    for y in 0..rh {
        let src = (ry + y) * w + rx;
        sub[y * rw..(y + 1) * rw].copy_from_slice(&clean_mask[src..src + rw]);
    }

    let gap_r = (((rw.min(rh) as f64) * 0.0055).round() as usize).clamp(2, 4);
    let max_line_thick = (((rw.min(rh) as f64) * 0.055).round() as usize).clamp(10, 32);

    let score_smeared = |smeared: &[u8], horizontal: bool| -> f64 {
        let total = rw * rh;
        let mut visited = vec![false; total];
        let mut stack = Vec::with_capacity(256);
        let mut energy = 0.0f64;

        for start in 0..total {
            if smeared[start] == 0 || visited[start] {
                continue;
            }
            visited[start] = true;
            stack.push(start);

            let mut ink_px = 0usize;
            let mut min_x = rw;
            let mut max_x = 0usize;
            let mut min_y = rh;
            let mut max_y = 0usize;

            while let Some(idx) = stack.pop() {
                ink_px += sub[idx] as usize;
                let cy = idx / rw;
                let cx = idx - cy * rw;
                min_x = min_x.min(cx);
                max_x = max_x.max(cx);
                min_y = min_y.min(cy);
                max_y = max_y.max(cy);

                let y_lo = cy.saturating_sub(1);
                let y_hi = (cy + 1).min(rh - 1);
                let x_lo = cx.saturating_sub(1);
                let x_hi = (cx + 1).min(rw - 1);
                for ny in y_lo..=y_hi {
                    let row = ny * rw;
                    for nx in x_lo..=x_hi {
                        let n_idx = row + nx;
                        if smeared[n_idx] == 1 && !visited[n_idx] {
                            visited[n_idx] = true;
                            stack.push(n_idx);
                        }
                    }
                }
            }

            if ink_px < 6 {
                continue;
            }
            let bw = max_x - min_x + 1;
            let bh = max_y - min_y + 1;
            let (major, minor) = if horizontal { (bw, bh) } else { (bh, bw) };
            if minor >= 4 && minor <= max_line_thick && major >= 10 {
                let aspect = (major as f64) / (minor as f64);
                if aspect >= 2.15 {
                    energy += (ink_px as f64) * (aspect.min(8.5) - 1.15);
                }
            }
        }
        energy
    };

    let smear_h = dilate_mask(&sub, rw, rh, gap_r, 0);
    let smear_v = dilate_mask(&sub, rw, rh, 0, gap_r);
    let h_energy = score_smeared(&smear_h, true);
    let v_energy = score_smeared(&smear_v, false);
    if h_energy + v_energy < 20.0 {
        0.0
    } else {
        (v_energy - h_energy) / (v_energy + h_energy)
    }
}

fn compute_strip_rhythm_axis_margin(
    clean_mask: &[u8],
    w: usize,
    h: usize,
    roi: &BoundingBoxRoi,
) -> f64 {
    let rx = roi.x.min(w.saturating_sub(1));
    let ry = roi.y.min(h.saturating_sub(1));
    let rw = roi.width.clamp(1, w - rx);
    let rh = roi.height.clamp(1, h - ry);
    if rw < 24 || rh < 24 {
        return 0.0;
    }

    let strip_span = (rw.min(rh) / 5).clamp(36, 72);

    let transition_energy = |proj: &[f32]| -> (f64, f64) {
        let n = proj.len();
        if n < 8 {
            return (0.0, 0.0);
        }
        let mean = proj.iter().map(|&v| v as f64).sum::<f64>() / (n as f64);
        if mean < 0.008 {
            return (0.0, 0.0);
        }
        let mut sm = vec![0.0f32; n];
        sm[0] = 0.75 * proj[0] + 0.25 * proj[1];
        for i in 1..(n - 1) {
            sm[i] = 0.25 * proj[i - 1] + 0.5 * proj[i] + 0.25 * proj[i + 1];
        }
        sm[n - 1] = 0.25 * proj[n - 2] + 0.75 * proj[n - 1];

        let mut diff_sq = 0.0f64;
        for i in 1..n {
            let d = (sm[i] - sm[i - 1]) as f64;
            diff_sq += d * d;
        }
        let denom = (mean * (1.0 - mean).max(0.05)).max(1e-4);
        let weight = mean * (n as f64);
        ((diff_sq / (n as f64)) / denom, weight)
    };

    let v_strips = (rw / strip_span).max(1);
    let v_w = rw / v_strips;
    let mut row_num = 0.0f64;
    let mut row_wt = 0.0f64;
    for s in 0..v_strips {
        let sx = rx + s * v_w;
        let mut proj = vec![0.0f32; rh];
        for y in 0..rh {
            let off = (ry + y) * w + sx;
            let sum: u32 = clean_mask[off..off + v_w].iter().map(|&v| v as u32).sum();
            proj[y] = (sum as f32) / (v_w as f32);
        }
        let (e, wt) = transition_energy(&proj);
        row_num += e * wt;
        row_wt += wt;
    }
    let local_row = if row_wt > 0.0 { row_num / row_wt } else { 0.0 };

    let h_strips = (rh / strip_span).max(1);
    let h_h = rh / h_strips;
    let mut col_num = 0.0f64;
    let mut col_wt = 0.0f64;
    for s in 0..h_strips {
        let sy = ry + s * h_h;
        let mut proj = vec![0.0f32; rw];
        for x in 0..rw {
            let mut sum = 0u32;
            for y in 0..h_h {
                sum += clean_mask[(sy + y) * w + rx + x] as u32;
            }
            proj[x] = (sum as f32) / (h_h as f32);
        }
        let (e, wt) = transition_energy(&proj);
        col_num += e * wt;
        col_wt += wt;
    }
    let local_col = if col_wt > 0.0 { col_num / col_wt } else { 0.0 };

    if local_row + local_col < 1e-5 {
        0.0
    } else {
        (local_col - local_row) / (local_col + local_row)
    }
}

pub fn read_exif_orientation(bytes: &[u8]) -> u32 {
    let mut cursor = Cursor::new(bytes);
    let Ok(exif) = exif::Reader::new().read_from_container(&mut cursor) else {
        return 1;
    };
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .filter(|&v| (1..=8).contains(&v))
        .unwrap_or(1)
}

pub fn apply_exif_orientation(img: DynamicImage, exif_tag: u32) -> DynamicImage {
    match exif_tag {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

fn rotate_dynamic(img: DynamicImage, cw_deg: RightAngleRotation) -> DynamicImage {
    match cw_deg {
        RightAngleRotation::Deg0 => img,
        RightAngleRotation::Deg90 => img.rotate90(),
        RightAngleRotation::Deg180 => img.rotate180(),
        RightAngleRotation::Deg270 => img.rotate270(),
    }
}

fn encode_image(img: &DynamicImage, fmt: ImageFormat) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    match fmt {
        ImageFormat::Png => {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            PngEncoder::new(&mut buf)
                .write_image(&rgba, w, h, image::ExtendedColorType::Rgba8)
                .map_err(|e| e.to_string())?;
        }
        _ => {
            let rgb = img.to_rgb8();
            let (w, h) = rgb.dimensions();
            JpegEncoder::new_with_quality(&mut buf, 98)
                .write_image(&rgb, w, h, image::ExtendedColorType::Rgb8)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(buf)
}

/// Normalizes EXIF orientation metadata (tags 2..=8) into upright pixel data without running
/// text-orientation heuristics. When `exif_tag == 1`, returns the original bytes untouched.
pub fn normalize_exif_buffer(
    input_buffer: &[u8],
) -> Result<(Vec<u8>, u32, u32, u16, bool), String> {
    let format = image::guess_format(input_buffer).unwrap_or(ImageFormat::Jpeg);
    let decoded = image::load_from_memory(input_buffer)
        .map_err(|e| format!("Invalid image buffer: unable to decode ({e})."))?;
    let exif_tag = read_exif_orientation(input_buffer);
    if exif_tag == 1 {
        let (w, h) = decoded.dimensions();
        return Ok((input_buffer.to_vec(), w, h, 0, false));
    }
    let exif_cw: u16 = match exif_tag {
        3 => 180,
        5 | 6 => 90,
        7 | 8 => 270,
        _ => 0,
    };
    let oriented = apply_exif_orientation(decoded, exif_tag);
    let (w, h) = oriented.dimensions();
    let encoded = encode_image(&oriented, format)?;
    Ok((encoded, w, h, exif_cw, true))
}

fn analyze_dynamic_image_orientation(
    base_img: &DynamicImage,
    options: &OrientationEngineOptions,
) -> OrientationAnalysisResult {
    let started = PerfTimer::start();
    let mut votes = Vec::new();

    let (orig_w, orig_h) = base_img.dimensions();
    let analysis_img = if orig_w > TARGET_DIM || orig_h > TARGET_DIM {
        base_img.resize(TARGET_DIM, TARGET_DIM, FilterType::Triangle)
    } else {
        base_img.clone()
    };

    let (cv_w_u32, cv_h_u32) = analysis_img.dimensions();
    let cv_w = cv_w_u32 as usize;
    let cv_h = cv_h_u32 as usize;

    let empty_result = |reason: String, votes: Vec<OrientationVote>| OrientationAnalysisResult {
        detected_rotation: RightAngleRotation::Deg0,
        confidence: 0.0,
        is_sideways: false,
        text_axis: "unclear",
        horizontal_periodicity_score: 0.0,
        vertical_periodicity_score: 0.0,
        periodicity_ratio: 1.0,
        ascender_polarity_score: 0.0,
        roi: BoundingBoxRoi {
            x: 0,
            y: 0,
            width: cv_w,
            height: cv_h,
            coverage_ratio: 1.0,
            ink_density: 0.0,
        },
        reason,
        corrected_buffer: None,
        votes,
        exif_applied: false,
        ink_coverage: 0.0,
        elapsed_ms: started.elapsed_ms(),
    };

    if cv_w.min(cv_h) < 32 || cv_w.max(cv_h) < MIN_ANALYSIS_DIM {
        return empty_result(
            "Image too small for reliable orientation analysis; left untouched.".to_string(),
            votes,
        );
    }

    let rgb = analysis_img.to_rgb8();
    let pixel_count = cv_w * cv_h;
    let mut gray = Vec::with_capacity(pixel_count);
    for px in rgb.pixels() {
        let g = ((px[0] as u32 * 299 + px[1] as u32 * 587 + px[2] as u32 * 114) / 1000) as u8;
        gray.push(g);
    }

    let (mut ink_mask, ink_count) = adaptive_ink_mask(&gray, cv_w, cv_h);
    let ink_coverage = (ink_count as f64) / (pixel_count as f64);
    if ink_coverage < 0.0015 {
        return empty_result(
            "Page is blank or nearly blank; no rotation applied.".to_string(),
            votes,
        );
    }

    remove_solid_bands(&mut ink_mask, cv_w, cv_h);
    let mut clean_mask = suppress_ruling_lines(&ink_mask, cv_w, cv_h);
    filter_non_glyph_blobs(&mut clean_mask, cv_w, cv_h);

    let remaining_ink: usize = clean_mask.iter().map(|&v| v as usize).sum();
    if (remaining_ink as f64) / (pixel_count as f64) < 0.001 {
        return empty_result(
            "No distinct text strokes detected; left untouched.".to_string(),
            votes,
        );
    }

    let (roi, _fallback) = detect_text_cluster_roi(&clean_mask, cv_w, cv_h);

    if let Some(forced) = options.force_rotation {
        return OrientationAnalysisResult {
            detected_rotation: forced,
            confidence: 1.0,
            is_sideways: forced.is_sideways(),
            text_axis: if forced.is_sideways() {
                "vertical"
            } else {
                "horizontal"
            },
            horizontal_periodicity_score: 0.0,
            vertical_periodicity_score: 0.0,
            periodicity_ratio: 1.0,
            ascender_polarity_score: 0.0,
            roi,
            reason: format!("Rotation forced to {}° CW by caller.", forced.as_u16()),
            corrected_buffer: None,
            votes: vec![OrientationVote {
                angle: forced,
                score: 1.0,
                source: "default",
            }],
            exif_applied: false,
            ink_coverage: (ink_coverage * 10_000.0).round() / 10_000.0,
            elapsed_ms: started.elapsed_ms(),
        };
    }

    let metrics = analyze_roi_projections(&clean_mask, cv_w, cv_h, &roi);
    let ratio = metrics.periodicity_ratio;

    let cand0 = evaluate_upright_candidate(&clean_mask, cv_w, cv_h, &roi, 0);
    let cand90 = evaluate_upright_candidate(&clean_mask, cv_w, cv_h, &roi, 1);
    let cand180 = evaluate_upright_candidate(&clean_mask, cv_w, cv_h, &roi, 2);
    let cand270 = evaluate_upright_candidate(&clean_mask, cv_w, cv_h, &roi, 3);

    let word_margin = compute_word_smear_axis_margin(&clean_mask, cv_w, cv_h, &roi);
    let strip_margin = compute_strip_rhythm_axis_margin(&clean_mask, cv_w, cv_h, &roi);
    let sideways_rhythm = (cand90.rhythm + cand270.rhythm) / 2.0;
    let upright_rhythm = (cand0.rhythm + cand180.rhythm) / 2.0;
    let global_axis = (sideways_rhythm - upright_rhythm) / (sideways_rhythm + upright_rhythm + 1e-6);

    let axis_margin = 0.56 * word_margin + 0.34 * strip_margin + 0.10 * global_axis;
    let axis_strength = (axis_margin.abs() / 0.45).min(1.0);

    votes.push(OrientationVote {
        angle: RightAngleRotation::Deg0,
        score: cand0.score,
        source: "ascender-asymmetry",
    });
    votes.push(OrientationVote {
        angle: RightAngleRotation::Deg90,
        score: cand90.score,
        source: "ascender-asymmetry",
    });
    votes.push(OrientationVote {
        angle: RightAngleRotation::Deg180,
        score: cand180.score,
        source: "ascender-asymmetry",
    });
    votes.push(OrientationVote {
        angle: RightAngleRotation::Deg270,
        score: cand270.score,
        source: "ascender-asymmetry",
    });

    let axis_is_vertical = axis_margin > 0.12
        && word_margin > 0.0
        && strip_margin > -0.05
        && (word_margin > 0.08 || strip_margin > 0.16 || global_axis > 0.14);
    let axis_is_horizontal = !axis_is_vertical
        && (axis_margin < -0.06
            || word_margin < -0.05
            || strip_margin < -0.08
            || (axis_margin < 0.02
                && cand0.bands >= 4
                && (cand0.ltr_margin.abs() >= 0.24 || cand0.polarity.abs() >= 0.14)));

    let mut detected_rotation;
    let text_axis: &'static str;
    let confidence: f64;
    let mut reason: String;
    let mut ascender_polarity_score = 0.0f64;

    if axis_is_vertical {
        text_axis = "vertical";
        ascender_polarity_score = cand90.polarity.max(cand270.polarity);
        let diff = directional_score(&cand90) - directional_score(&cand270);
        let ltr_diff = cand90.ltr_margin - cand270.ltr_margin;
        if diff.abs() >= 0.04 {
            detected_rotation = if diff > 0.0 {
                RightAngleRotation::Deg90
            } else {
                RightAngleRotation::Deg270
            };
            let sign_margin = (diff.abs() / 0.32).min(1.0);
            confidence = (0.45 * axis_strength + 0.55 * sign_margin).min(0.97);
            reason = format!(
                "Sideways text lines confirmed (word={:.2}, strip={:.2}); glyph baseline & LTR cues => {}° CW rotation.",
                word_margin,
                strip_margin,
                detected_rotation.as_u16()
            );
        } else if ltr_diff.abs() >= 0.04 {
            detected_rotation = if ltr_diff > 0.0 {
                RightAngleRotation::Deg90
            } else {
                RightAngleRotation::Deg270
            };
            let sign_margin = (ltr_diff.abs() / 0.30).min(1.0);
            confidence = (0.45 * axis_strength + 0.40 * sign_margin).min(0.88);
            reason = format!(
                "Sideways text lines confirmed (word={:.2}, strip={:.2}); LTR margin alignment => {}° CW rotation.",
                word_margin,
                strip_margin,
                detected_rotation.as_u16()
            );
        } else if axis_margin > 0.14 {
            let mapped90 = map_rect_90(
                Rect {
                    x: roi.x,
                    y: roi.y,
                    w: roi.width,
                    h: roi.height,
                },
                cv_w,
                cv_h,
                1,
            );
            let norm_cy = (mapped90.y as f64 + mapped90.h as f64 * 0.5) / (cv_w.max(1) as f64);
            let norm_cx = (mapped90.x as f64 + mapped90.w as f64 * 0.5) / (cv_h.max(1) as f64);
            let mut top_left_bias = (0.5 - norm_cy) + 0.45 * (0.5 - norm_cx);
            if options.directional_prior == DirectionalPrior::Mirror {
                top_left_bias = -top_left_bias;
            }
            if top_left_bias.abs() >= 0.03 {
                detected_rotation = if top_left_bias >= 0.0 {
                    RightAngleRotation::Deg90
                } else {
                    RightAngleRotation::Deg270
                };
                votes.push(OrientationVote {
                    angle: detected_rotation,
                    score: 0.40,
                    source: "quadrant-prior",
                });
                confidence = (0.45 * axis_strength + 0.25).min(0.80);
                reason = format!(
                    "Sideways text lines confirmed (word={:.2}); layout top-origin prior => {}° CW rotation.",
                    word_margin,
                    detected_rotation.as_u16()
                );
            } else if axis_margin > 0.20 && cv_w > cv_h {
                detected_rotation = if diff.abs() >= 0.005 {
                    if diff > 0.0 {
                        RightAngleRotation::Deg90
                    } else {
                        RightAngleRotation::Deg270
                    }
                } else if options.directional_prior == DirectionalPrior::Mirror {
                    RightAngleRotation::Deg270
                } else {
                    RightAngleRotation::Deg90
                };
                votes.push(OrientationVote {
                    angle: detected_rotation,
                    score: 0.35,
                    source: "sideways-landscape-prior",
                });
                confidence = (0.40 * axis_strength + 0.18).max(options.min_confidence).min(0.70);
                reason = format!(
                    "Strong sideways text lines on landscape frame (word={:.2}, strip={:.2}) => {}° CW rotation.",
                    word_margin,
                    strip_margin,
                    detected_rotation.as_u16()
                );
            } else {
                detected_rotation = RightAngleRotation::Deg0;
                confidence = 0.0;
                reason = "Sideways sparse content has symmetric layout and unclear top/bottom; left untouched.".to_string();
            }
        } else {
            detected_rotation = RightAngleRotation::Deg0;
            confidence = 0.0;
            reason = "Weak sideways cue without directional confirmation; left untouched.".to_string();
        }
    } else if axis_is_horizontal {
        text_axis = "horizontal";
        ascender_polarity_score = cand0.polarity;
        let dir0 = directional_score(&cand0);
        let dir180 = directional_score(&cand180);
        let dir_delta = dir180 - dir0;

        // Vertical ink balance (top 25% vs bottom 25% of interior frame): corroborates upside-down
        // partially filled pages where the unused bottom margin sits at the top of the image.
        let bx0 = (cv_w * 3) / 100;
        let bx1 = cv_w.saturating_sub(bx0).max(bx0 + 1);
        let by0 = (cv_h * 3) / 100;
        let by1 = cv_h.saturating_sub(by0).max(by0 + 1);
        let band_h = ((by1 - by0) / 4).max(1);
        let mut top_ink = 0usize;
        let mut bot_ink = 0usize;
        for y in by0..(by0 + band_h) {
            let row = y * cv_w;
            for x in bx0..bx1 {
                top_ink += clean_mask[row + x] as usize;
            }
        }
        for y in (by1 - band_h)..by1 {
            let row = y * cv_w;
            for x in bx0..bx1 {
                bot_ink += clean_mask[row + x] as usize;
            }
        }
        let bottom_heavy = if top_ink + bot_ink >= 40 {
            ((bot_ink as f64) - (top_ink as f64)) / ((bot_ink + top_ink) as f64)
        } else {
            0.0
        };

        let polarity_and_ltr = cand0.polarity < -0.06
            && cand180.polarity > 0.05
            && cand0.ltr_margin < -0.04
            && cand180.ltr_margin > 0.04
            && dir_delta > 0.15;
        let strong_polarity = cand0.polarity < -0.18
            && cand180.polarity > 0.14
            && dir_delta > 0.18;
        let strong_ltr_inverted = cand0.ltr_margin < -0.24
            && cand180.ltr_margin > 0.20
            && cand0.polarity <= 0.02
            && cand180.polarity >= -0.02
            && (cand0.polarity < -0.02 || bottom_heavy > 0.16)
            && dir_delta > 0.12;

        if cand0.bands >= 3 && (polarity_and_ltr || strong_polarity || strong_ltr_inverted) {
            detected_rotation = RightAngleRotation::Deg180;
            let margin_strength = (dir_delta / 0.45)
                .max((cand180.ltr_margin - cand0.ltr_margin) / 0.80)
                .min(1.0);
            confidence = (0.38 + 0.58 * margin_strength).min(0.96);
            reason = if polarity_and_ltr {
                "Horizontal text lines; inverted ascender/baseline polarity and LTR margin => 180° rotation.".to_string()
            } else if strong_polarity {
                "Horizontal text lines; strong inverted ascender/baseline polarity => 180° rotation.".to_string()
            } else {
                "Horizontal text lines; strong inverted right-aligned/ragged-left margin & layout cues => 180° rotation.".to_string()
            };
        } else {
            detected_rotation = RightAngleRotation::Deg0;
            confidence = (0.40 + 0.55 * (cand0.polarity.max(0.0) / 0.22).min(1.0)).min(0.97);
            reason =
                "Horizontal text lines, directional cues read upright; document already upright."
                    .to_string();
        }
    } else {
        text_axis = "unclear";
        detected_rotation = RightAngleRotation::Deg0;
        confidence = 0.0;
        reason = "Text-line axis ambiguous across all four rotations; no rotation applied."
            .to_string();
    }

    if detected_rotation != RightAngleRotation::Deg0 && confidence < options.min_confidence {
        reason = format!(
            "{reason} (confidence {:.2} below gate {}; skipped)",
            confidence, options.min_confidence
        );
        detected_rotation = RightAngleRotation::Deg0;
    }

    OrientationAnalysisResult {
        detected_rotation,
        confidence: (confidence * 100.0).round() / 100.0,
        is_sideways: detected_rotation.is_sideways(),
        text_axis,
        horizontal_periodicity_score: (metrics.row_energy * 1000.0).round() / 1000.0,
        vertical_periodicity_score: (metrics.col_energy * 1000.0).round() / 1000.0,
        periodicity_ratio: (ratio * 1000.0).round() / 1000.0,
        ascender_polarity_score: (ascender_polarity_score * 1000.0).round() / 1000.0,
        roi,
        reason,
        corrected_buffer: None,
        votes,
        exif_applied: false,
        ink_coverage: (ink_coverage * 10_000.0).round() / 10_000.0,
        elapsed_ms: started.elapsed_ms(),
    }
}

/// Directly analyzes an already-decoded RGBA buffer without JPEG re-encoding roundtrips.
pub fn analyze_rgba_orientation(
    rgba: &[u8],
    width: u32,
    height: u32,
    options: &OrientationEngineOptions,
) -> OrientationAnalysisResult {
    let Some(img_buf) = RgbaImage::from_raw(width, height, rgba.to_vec()) else {
        return OrientationAnalysisResult {
            detected_rotation: RightAngleRotation::Deg0,
            confidence: 0.0,
            is_sideways: false,
            text_axis: "unclear",
            horizontal_periodicity_score: 0.0,
            vertical_periodicity_score: 0.0,
            periodicity_ratio: 1.0,
            ascender_polarity_score: 0.0,
            roi: BoundingBoxRoi {
                x: 0,
                y: 0,
                width: width as usize,
                height: height as usize,
                coverage_ratio: 1.0,
                ink_density: 0.0,
            },
            reason: "Invalid RGBA buffer dimensions; left untouched.".to_string(),
            corrected_buffer: None,
            votes: Vec::new(),
            exif_applied: false,
            ink_coverage: 0.0,
            elapsed_ms: 0,
        };
    };
    let dyn_img = DynamicImage::ImageRgba8(img_buf);
    let mut no_buf_opts = options.clone();
    no_buf_opts.return_rotated_buffer = false;
    analyze_dynamic_image_orientation(&dyn_img, &no_buf_opts)
}

pub fn analyze_and_correct_buffer_orientation(
    input_buffer: &[u8],
    options: &OrientationEngineOptions,
) -> Result<OrientationAnalysisResult, String> {
    let started = PerfTimer::start();
    let format = image::guess_format(input_buffer).unwrap_or(ImageFormat::Jpeg);
    let decoded = image::load_from_memory(input_buffer)
        .map_err(|e| format!("Invalid image buffer: unable to decode metadata ({e})."))?;

    let exif_tag = read_exif_orientation(input_buffer);
    let exif_applied = exif_tag > 1;
    let exif_cw: i32 = match exif_tag {
        3 => 180,
        5 | 6 => 90,
        7 | 8 => 270,
        _ => 0,
    };

    // Apply EXIF orientation FIRST so pixel analysis operates in the camera's intended frame
    // and never double-rotates EXIF-tagged captures.
    let base_img = apply_exif_orientation(decoded, exif_tag);

    let mut res = analyze_dynamic_image_orientation(&base_img, options);
    let content_angle = res.detected_rotation;
    let effective_rotation =
        RightAngleRotation::from_degrees(exif_cw + content_angle.as_u16() as i32);

    if exif_applied && content_angle == RightAngleRotation::Deg0 {
        res.reason = format!("{} (EXIF orientation applied)", res.reason);
    }

    let corrected_buffer = if !options.return_rotated_buffer {
        None
    } else if !exif_applied && content_angle == RightAngleRotation::Deg0 {
        Some(input_buffer.to_vec())
    } else {
        let out_img = rotate_dynamic(base_img, content_angle);
        Some(encode_image(&out_img, format)?)
    };

    res.detected_rotation = effective_rotation;
    res.is_sideways = effective_rotation.is_sideways();
    res.exif_applied = exif_applied;
    res.corrected_buffer = corrected_buffer;
    res.elapsed_ms = started.elapsed_ms();
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    /// Synthesizes an upright page with realistic LTR lines + ascender spikes,
    /// then rotates it CCW so the engine must recover the exact CW angle.
    fn synthetic_page_png(ccw_turns: usize) -> Vec<u8> {
        let w = 420u32;
        let h = 560u32;
        let mut img = RgbImage::from_pixel(w, h, Rgb([248, 248, 246]));

        let line_lengths = [310u32, 260, 330, 220, 305, 280, 335, 195, 295, 250, 320, 210];
        for (idx, &len) in line_lengths.iter().enumerate() {
            let base_y = 65 + (idx as u32) * 36;
            let left_x = 48u32;
            // Dense x-height core (6px tall)
            for dy in 0..6 {
                for dx in 0..len {
                    if (dx / 11) % 5 != 4 {
                        img.put_pixel(left_x + dx, base_y + dy, Rgb([25, 28, 35]));
                    }
                }
            }
            // Frequent ascenders above core (6px tall every ~14px) vs rare descenders
            for dx in (2..len).step_by(14) {
                for dy in 1..=6 {
                    img.put_pixel(left_x + dx, base_y - dy, Rgb([25, 28, 35]));
                    if left_x + dx + 1 < w {
                        img.put_pixel(left_x + dx + 1, base_y - dy, Rgb([25, 28, 35]));
                    }
                }
            }
            for dx in (40..len).step_by(75) {
                for dy in 6..=9 {
                    img.put_pixel(left_x + dx, base_y + dy, Rgb([25, 28, 35]));
                }
            }
        }

        let mut dyn_img = DynamicImage::ImageRgb8(img);
        for _ in 0..(ccw_turns % 4) {
            dyn_img = dyn_img.rotate270();
        }
        encode_image(&dyn_img, ImageFormat::Png).unwrap()
    }

    #[test]
    fn detects_all_four_cardinal_orientations_accurately() {
        let opts = OrientationEngineOptions {
            return_rotated_buffer: false,
            ..Default::default()
        };

        // 0 turns => 0 deg needed
        let r0 = analyze_and_correct_buffer_orientation(&synthetic_page_png(0), &opts).unwrap();
        assert_eq!(r0.detected_rotation, RightAngleRotation::Deg0);

        // 1 CCW turn (90° CCW) => needs 90° CW to restore upright
        let r90 = analyze_and_correct_buffer_orientation(&synthetic_page_png(1), &opts).unwrap();
        assert_eq!(r90.detected_rotation, RightAngleRotation::Deg90);

        // 2 CCW turns (180°) => needs 180° CW to restore upright
        let r180 = analyze_and_correct_buffer_orientation(&synthetic_page_png(2), &opts).unwrap();
        assert_eq!(r180.detected_rotation, RightAngleRotation::Deg180);

        // 3 CCW turns (90° CW) => needs 270° CW to restore upright
        let r270 = analyze_and_correct_buffer_orientation(&synthetic_page_png(3), &opts).unwrap();
        assert_eq!(r270.detected_rotation, RightAngleRotation::Deg270);
    }
}
