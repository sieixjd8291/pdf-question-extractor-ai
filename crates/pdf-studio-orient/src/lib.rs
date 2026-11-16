use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageEncoder, ImageFormat};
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
}

const TARGET_DIM: u32 = 720;
const MIN_ANALYSIS_DIM: usize = 80;
const MIN_ROI_INK_DENSITY: f64 = 0.035;
const MIN_ROI_COVERAGE: f64 = 0.04;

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
    let win = 15usize.max(((w.min(h) as f64) * 0.05).round() as usize);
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
            if (v as f64) < local_mean * 0.88 && v < 235 {
                mask[row_offset + x] = 1;
                ink_count += 1;
            }
        }
    }
    (mask, ink_count)
}

pub fn remove_solid_bands(mask: &mut [u8], w: usize, h: usize) {
    let band_limit_w = ((w as f64) * 0.5).round() as usize;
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
    let band_limit_h = ((h as f64) * 0.5).round() as usize;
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
    let total_pixels = (width * height) as f64;
    let radius = (((width.min(height) as f64) * 0.03).round() as usize).clamp(5, 24);
    let dilated = dilate_mask(clean_mask, width, height, radius, radius);
    let components = find_content_block_components(&dilated, width, height);

    let min_comp_area = (total_pixels * 0.012) as usize;
    for comp in components.into_iter().filter(|c| c.area >= min_comp_area).take(4) {
        let tightened = tighten_box_to_ink(clean_mask, width, height, comp.box_rect);
        let box_area = (tightened.w * tightened.h) as f64;
        if box_area < total_pixels * MIN_ROI_COVERAGE {
            continue;
        }
        let ink = count_ink_in_box(clean_mask, width, height, tightened) as f64;
        let ink_density = ink / box_area;
        if ink_density < MIN_ROI_INK_DENSITY {
            continue;
        }
        return (
            BoundingBoxRoi {
                x: tightened.x,
                y: tightened.y,
                width: tightened.w,
                height: tightened.h,
                coverage_ratio: box_area / total_pixels,
                ink_density,
            },
            false,
        );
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

fn measure_band_asymmetry(
    proj: &[f32],
    strip_size: usize,
    max_band_len: usize,
) -> (f64, f64, usize) {
    let n = proj.len();
    let gap_threshold = (2.0f32).max((strip_size as f32) * 0.02);
    let mut upper = 0.0f64;
    let mut lower = 0.0f64;
    let mut bands = 0usize;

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
        let end = i;
        let band_len = end - start;
        if band_len < 4 || band_len > max_band_len {
            continue;
        }
        let mut peak_idx = start;
        let mut band_ink = 0.0f64;
        for k in start..end {
            band_ink += proj[k] as f64;
            if proj[k] > proj[peak_idx] {
                peak_idx = k;
            }
        }
        if band_ink < (strip_size as f64) * 0.25 {
            continue;
        }
        let core_threshold = proj[peak_idx] * 0.5;
        let mut core_start = peak_idx;
        while core_start > start && proj[core_start - 1] >= core_threshold {
            core_start -= 1;
        }
        let mut core_end = peak_idx;
        while core_end + 1 < end && proj[core_end + 1] >= core_threshold {
            core_end += 1;
        }
        for k in start..core_start {
            upper += proj[k] as f64;
        }
        for k in (core_end + 1)..end {
            lower += proj[k] as f64;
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
    let mut bands = 0usize;

    if horizontal_axis {
        let strip_count = (((rw as f64) / 90.0).round() as usize).clamp(2, 8);
        let strip_w = rw / strip_count;
        if strip_w < 24 {
            return (0.0, 0);
        }
        let max_band_h = 10usize.max(((rh as f64) * 0.14).round() as usize);
        for s in 0..strip_count {
            let sx = rx + s * strip_w;
            let mut proj = vec![0.0f32; rh];
            for y in 0..rh {
                let row_offset = (ry + y) * width + sx;
                let sum: u32 = mask[row_offset..row_offset + strip_w]
                    .iter()
                    .map(|&v| v as u32)
                    .sum();
                proj[y] = sum as f32;
            }
            let (u, l, b) = measure_band_asymmetry(&proj, strip_w, max_band_h);
            upper_total += u;
            lower_total += l;
            bands += b;
        }
    } else {
        let strip_count = (((rh as f64) / 90.0).round() as usize).clamp(2, 8);
        let strip_h = rh / strip_count;
        if strip_h < 24 {
            return (0.0, 0);
        }
        let max_band_w = 10usize.max(((rw as f64) * 0.14).round() as usize);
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

    if bands < 3 || upper_total + lower_total < 1e-4 {
        return (0.0, bands);
    }
    ((upper_total - lower_total) / (upper_total + lower_total), bands)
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
    if rw < 60 {
        return 0.0;
    }

    let mut row_proj = vec![0.0f32; rh];
    let mut first_x = vec![-1i32; rh];
    let mut last_x = vec![-1i32; rh];

    for y in 0..rh {
        let row_offset = (ry + y) * width + rx;
        let row_slice = &mask[row_offset..row_offset + rw];
        let mut sum = 0u32;
        for (x, &px) in row_slice.iter().enumerate() {
            if px == 1 {
                sum += 1;
                if first_x[y] == -1 {
                    first_x[y] = x as i32;
                }
                last_x[y] = x as i32;
            }
        }
        row_proj[y] = sum as f32;
    }
    smooth_profile(&mut row_proj);

    let gap_threshold = (2.0f32).max((rw as f32) * 0.02);
    let max_band_h = 10usize.max(((rh as f64) * 0.14).round() as usize);
    let mut starts = Vec::new();
    let mut ends = Vec::new();

    let mut i = 0usize;
    while i < rh {
        if row_proj[i] <= gap_threshold {
            i += 1;
            continue;
        }
        let start = i;
        while i < rh && row_proj[i] > gap_threshold {
            i += 1;
        }
        let end = i;
        let band_len = end - start;
        if band_len < 4 || band_len > max_band_h {
            continue;
        }
        let mut s_sum = 0.0f64;
        let mut e_sum = 0.0f64;
        let mut n = 0usize;
        for y in start..end {
            if first_x[y] >= 0 {
                s_sum += first_x[y] as f64;
                e_sum += last_x[y] as f64;
                n += 1;
            }
        }
        if n < 2 {
            continue;
        }
        let s_mean = s_sum / (n as f64);
        let e_mean = e_sum / (n as f64);
        if e_mean - s_mean < (rw as f64) * 0.15 {
            continue;
        }
        starts.push(s_mean);
        ends.push(e_mean);
    }

    if starts.len() < 6 {
        return 0.0;
    }
    let var_of = |arr: &[f64]| -> f64 {
        let mean = arr.iter().sum::<f64>() / (arr.len() as f64);
        arr.iter().map(|&v| (v - mean) * (v - mean)).sum::<f64>() / (arr.len() as f64)
    };
    let start_var = var_of(&starts);
    let end_var = var_of(&ends);
    if start_var + end_var < 1e-4 {
        return 0.0;
    }
    (end_var - start_var) / (end_var + start_var)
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
    let (polarity, _) = compute_roi_ascender_polarity(&rot_mask, rw, rh, &mapped_roi, true);
    let ltr_margin = compute_roi_ltr_margin_score(&rot_mask, rw, rh, &mapped_roi);
    let score = 0.25 * rhythm + 0.4 * polarity + 0.35 * ltr_margin;
    CandidateEval {
        rhythm,
        polarity,
        ltr_margin,
        score,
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

fn read_exif_orientation(bytes: &[u8]) -> u32 {
    let mut cursor = Cursor::new(bytes);
    let Ok(exif) = exif::Reader::new().read_from_container(&mut cursor) else {
        return 1;
    };
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .filter(|&v| (1..=8).contains(&v))
        .unwrap_or(1)
}

fn apply_exif_mirror_bake(img: DynamicImage, exif_tag: u32) -> DynamicImage {
    match exif_tag {
        2 => img.fliph(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        7 => img.rotate270().fliph(),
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
            JpegEncoder::new_with_quality(&mut buf, 92)
                .write_image(&rgb, w, h, image::ExtendedColorType::Rgb8)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(buf)
}

pub fn analyze_and_correct_buffer_orientation(
    input_buffer: &[u8],
    options: &OrientationEngineOptions,
) -> Result<OrientationAnalysisResult, String> {
    let started = PerfTimer::start();
    let mut votes = Vec::new();

    let format = image::guess_format(input_buffer).unwrap_or(ImageFormat::Jpeg);
    let decoded = image::load_from_memory(input_buffer)
        .map_err(|e| format!("Invalid image buffer: unable to decode metadata ({e})."))?;

    let exif_tag = read_exif_orientation(input_buffer);
    let exif_applied = exif_tag > 1;
    let (exif_is_pure_rot, exif_cw) = match exif_tag {
        1 => (true, 0i32),
        3 => (true, 180),
        6 => (true, 90),
        8 => (true, 270),
        _ => (false, 0),
    };

    let needs_mirror_bake = exif_tag > 1 && !exif_is_pure_rot;
    let base_img = if needs_mirror_bake {
        apply_exif_mirror_bake(decoded, exif_tag)
    } else {
        decoded
    };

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
        corrected_buffer: if options.return_rotated_buffer {
            Some(input_buffer.to_vec())
        } else {
            None
        },
        votes,
        exif_applied,
        ink_coverage: 0.0,
        elapsed_ms: started.elapsed_ms(),
    };

    if cv_w.max(cv_h) < MIN_ANALYSIS_DIM {
        return Ok(empty_result(
            "Image too small for reliable orientation analysis; left untouched.".to_string(),
            votes,
        ));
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
    if ink_coverage < 0.002 {
        return Ok(empty_result(
            "Page is blank or nearly blank; no rotation applied.".to_string(),
            votes,
        ));
    }

    remove_solid_bands(&mut ink_mask, cv_w, cv_h);
    let clean_mask = suppress_ruling_lines(&ink_mask, cv_w, cv_h);
    let (roi, fallback) = detect_text_cluster_roi(&clean_mask, cv_w, cv_h);
    if fallback {
        return Ok(empty_result(
            "No dense handwriting cluster found (ROI fallback); rotation skipped for safety."
                .to_string(),
            votes,
        ));
    }

    let finish_rotation = |content_angle: RightAngleRotation| -> Result<Option<Vec<u8>>, String> {
        if !options.return_rotated_buffer {
            return Ok(None);
        }
        if needs_mirror_bake {
            let out = rotate_dynamic(base_img.clone(), content_angle);
            return encode_image(&out, format).map(Some);
        }
        let total = RightAngleRotation::from_degrees(exif_cw + content_angle.as_u16() as i32);
        if total == RightAngleRotation::Deg0 {
            return Ok(Some(input_buffer.to_vec()));
        }
        let out = rotate_dynamic(base_img.clone(), total);
        encode_image(&out, format).map(Some)
    };

    if let Some(forced) = options.force_rotation {
        let corrected_buffer = finish_rotation(forced)?;
        return Ok(OrientationAnalysisResult {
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
            corrected_buffer,
            votes: vec![OrientationVote {
                angle: forced,
                score: 1.0,
                source: "default",
            }],
            exif_applied,
            ink_coverage: (ink_coverage * 10_000.0).round() / 10_000.0,
            elapsed_ms: started.elapsed_ms(),
        });
    }

    let metrics = analyze_roi_projections(&clean_mask, cv_w, cv_h, &roi);
    let ratio = metrics.periodicity_ratio;

    let cand0 = evaluate_upright_candidate(&clean_mask, cv_w, cv_h, &roi, 0);
    let cand90 = evaluate_upright_candidate(&clean_mask, cv_w, cv_h, &roi, 1);
    let cand180 = evaluate_upright_candidate(&clean_mask, cv_w, cv_h, &roi, 2);
    let cand270 = evaluate_upright_candidate(&clean_mask, cv_w, cv_h, &roi, 3);

    let sideways_rhythm = (cand90.rhythm + cand270.rhythm) / 2.0;
    let upright_rhythm = (cand0.rhythm + cand180.rhythm) / 2.0;
    let axis_margin = (sideways_rhythm - upright_rhythm) / (sideways_rhythm + upright_rhythm + 1e-6);
    let axis_strength = (axis_margin.abs() / 0.5).min(1.0);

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

    let mut detected_rotation;
    let text_axis: &'static str;
    let mut confidence: f64;
    let mut reason: String;
    let mut ascender_polarity_score = 0.0f64;

    if axis_margin > 0.08 {
        text_axis = "vertical";
        ascender_polarity_score = cand90.polarity.max(cand270.polarity);
        let diff = directional_score(&cand90) - directional_score(&cand270);
        let sign_margin = if diff.abs() < 0.03 {
            let cx = (roi.x as f64 + roi.width as f64 / 2.0) / (cv_w as f64);
            let cy = (roi.y as f64 + roi.height as f64 / 2.0) / (cv_h as f64);
            let mut d = 0.5 - cy + (0.5 - cx) * 0.5;
            if options.directional_prior == DirectionalPrior::Mirror {
                d = -d;
            }
            detected_rotation = if d >= 0.0 {
                RightAngleRotation::Deg90
            } else {
                RightAngleRotation::Deg270
            };
            votes.push(OrientationVote {
                angle: detected_rotation,
                score: 0.35,
                source: "quadrant-prior",
            });
            let quad = if d >= 0.0 { "top/left" } else { "bottom/right" };
            reason = format!(
                "Sideways page confirmed by rotation cross-check (rhythm {:.2} vs {:.2}); directional evidence weak, dense cluster sits in the {quad} quadrant => {}° CW rotation.",
                sideways_rhythm,
                upright_rhythm,
                detected_rotation.as_u16()
            );
            0.35
        } else {
            detected_rotation = if diff > 0.0 {
                RightAngleRotation::Deg90
            } else {
                RightAngleRotation::Deg270
            };
            reason = format!(
                "Sideways page confirmed by rotation cross-check (rhythm {:.2} vs {:.2}); ascender polarity + LTR margin verified on rotated masks => {}° CW rotation.",
                sideways_rhythm,
                upright_rhythm,
                detected_rotation.as_u16()
            );
            (diff.abs() / 0.45).min(1.0)
        };

        let winner_rhythm = if detected_rotation == RightAngleRotation::Deg90 {
            cand90.rhythm
        } else {
            cand270.rhythm
        };
        confidence = 0.35 * axis_strength + 0.65 * sign_margin;
        if winner_rhythm < 0.35 {
            confidence *= 0.5;
            reason.push_str(" (weak post-rotation rhythm; confidence reduced)");
        }
    } else if axis_margin < -0.08 {
        text_axis = "horizontal";
        ascender_polarity_score = cand0.polarity;
        let dir0 = directional_score(&cand0);
        let dir180 = directional_score(&cand180);
        let ltr_agrees = cand0.ltr_margin < -0.02;
        let strong_polarity = cand0.polarity < -0.2 && cand180.polarity > 0.2;

        if cand0.polarity < -0.08 && dir180 - dir0 > 0.12 && (ltr_agrees || strong_polarity) {
            detected_rotation = RightAngleRotation::Deg180;
            confidence = (0.3 + 0.65 * ((dir180 - dir0) / 0.5).min(1.0)).min(0.95);
            reason = if ltr_agrees {
                "Horizontal text lines; ascender polarity AND LTR margin both inverted => 180° rotation.".to_string()
            } else {
                "Horizontal text lines; strong inverted ascender polarity (verified on 180° candidate) => 180° rotation.".to_string()
            };
        } else {
            detected_rotation = RightAngleRotation::Deg0;
            confidence = (0.3 + 0.65 * (cand0.polarity.max(0.0) / 0.22).min(1.0)).min(0.95);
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

    let corrected_buffer = finish_rotation(detected_rotation)?;

    Ok(OrientationAnalysisResult {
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
        corrected_buffer,
        votes,
        exif_applied,
        ink_coverage: (ink_coverage * 10_000.0).round() / 10_000.0,
        elapsed_ms: started.elapsed_ms(),
    })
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
