use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScanFilterId {
    Original,
    Superscan,
    Magic,
    Gray,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScanAdjustments {
    pub brightness: f32, // 0..100, 50 = neutral
    pub contrast: f32,   // 0..100, 50 = neutral
    pub sharpen: f32,    // 0..100, 0 = off
    pub saturation: f32, // 0..100, 50 = neutral
}

impl Default for ScanAdjustments {
    fn default() -> Self {
        Self {
            brightness: 50.0,
            contrast: 50.0,
            sharpen: 0.0,
            saturation: 50.0,
        }
    }
}

impl ScanAdjustments {
    #[inline]
    pub fn is_neutral(&self) -> bool {
        (self.brightness - 50.0).abs() < 0.01
            && (self.contrast - 50.0).abs() < 0.01
            && self.sharpen.abs() < 0.01
            && (self.saturation - 50.0).abs() < 0.01
    }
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

#[inline]
fn smooth01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

const CHROMA_LIN: f32 = 32.0;
const CHROMA_MAX: f32 = 52.0;

#[inline]
fn soft_chroma(v: f32) -> f32 {
    let a = v.abs();
    if a <= CHROMA_LIN {
        return v;
    }
    let extra = a - CHROMA_LIN;
    let room = CHROMA_MAX - CHROMA_LIN;
    let sign = if v < 0.0 { -1.0 } else { 1.0 };
    sign * (CHROMA_LIN + (room * extra) / (extra + room))
}

/// Huang's O(1)-per-pixel running-histogram median filter (1:1 port of `medianBlur` in `scannerFilters.ts`).
pub fn median_blur(gray: &[u8], w: usize, h: usize, radius: isize) -> Vec<u8> {
    let mut out = vec![0u8; w * h];
    let mut hist = [0u32; 256];
    let clamp_y = |y: isize| -> usize { y.clamp(0, (h as isize) - 1) as usize };
    let clamp_x = |x: isize| -> usize { x.clamp(0, (w as isize) - 1) as usize };
    let win = (2 * radius + 1) as u32;
    let half = ((win * win) + 1) >> 1;

    for y in 0..h {
        hist.fill(0);
        for dx in -radius..=(radius - 1) {
            let sx = clamp_x(dx);
            for dy in -radius..=radius {
                let sy = clamp_y(y as isize + dy);
                hist[gray[sy * w + sx] as usize] += 1;
            }
        }
        let mut med = 0usize;
        let mut cnt_le = hist[0];
        for x in 0..w {
            let ax = clamp_x(x as isize + radius);
            for dy in -radius..=radius {
                let v = gray[clamp_y(y as isize + dy) * w + ax] as usize;
                hist[v] += 1;
                if v <= med {
                    cnt_le += 1;
                }
            }
            while cnt_le < half && med < 255 {
                med += 1;
                cnt_le += hist[med];
            }
            while med > 0 && cnt_le.saturating_sub(hist[med]) >= half {
                cnt_le -= hist[med];
                med -= 1;
            }
            out[y * w + x] = med as u8;
            let rx = clamp_x(x as isize - radius);
            for dy in -radius..=radius {
                let v = gray[clamp_y(y as isize + dy) * w + rx] as usize;
                hist[v] -= 1;
                if v <= med {
                    cnt_le -= 1;
                }
            }
        }
    }
    out
}

pub fn box_blur_channel(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if r == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let mut tmp = vec![0.0f32; w * h];
    let mut out = vec![0.0f32; w * h];
    let inv = 1.0 / ((2 * r + 1) as f32);
    let r_i = r as isize;

    for y in 0..h {
        let row = y * w;
        let mut sum = 0.0f32;
        for k in -r_i..=r_i {
            let kx = k.clamp(0, (w as isize) - 1) as usize;
            sum += src[row + kx];
        }
        for x in 0..w {
            tmp[row + x] = sum * inv;
            let add_x = ((x as isize) + r_i + 1).clamp(0, (w as isize) - 1) as usize;
            let sub_x = ((x as isize) - r_i).clamp(0, (w as isize) - 1) as usize;
            sum += src[row + add_x] - src[row + sub_x];
        }
    }

    for x in 0..w {
        let mut sum = 0.0f32;
        for k in -r_i..=r_i {
            let ky = k.clamp(0, (h as isize) - 1) as usize;
            sum += tmp[ky * w + x];
        }
        for y in 0..h {
            out[y * w + x] = sum * inv;
            let add_y = ((y as isize) + r_i + 1).clamp(0, (h as isize) - 1) as usize;
            let sub_y = ((y as isize) - r_i).clamp(0, (h as isize) - 1) as usize;
            sum += tmp[add_y * w + x] - tmp[sub_y * w + x];
        }
    }
    out
}

fn boxes_for_gauss(sigma: f32, boxes: usize) -> Vec<usize> {
    let b = boxes as f32;
    let w_ideal = ((12.0 * sigma * sigma) / b + 1.0).sqrt();
    let mut wl = w_ideal.floor() as isize;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wl = wl.max(1);
    let wu = wl + 2;
    let wl_f = wl as f32;
    let m = ((12.0 * sigma * sigma - b * wl_f * wl_f - 4.0 * b * wl_f - 3.0 * b)
        / (-4.0 * wl_f - 4.0))
        .round() as isize;
    (0..boxes)
        .map(|i| if (i as isize) < m { wl as usize } else { wu as usize })
        .collect()
}

pub fn gauss_blur_channel(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma < 0.4 {
        return src.to_vec();
    }
    let mut cur = src.to_vec();
    for size in boxes_for_gauss(sigma, 3) {
        let r = ((size.saturating_sub(1)) >> 1).max(1);
        cur = box_blur_channel(&cur, w, h, r);
    }
    cur
}

fn sliding_extreme(
    src: &[f32],
    dst: &mut [f32],
    w: usize,
    h: usize,
    r: usize,
    vertical: bool,
    is_max: bool,
) {
    let lines = if vertical { w } else { h };
    let len = if vertical { h } else { w };
    let stride = if vertical { w } else { 1 };
    let cap = 2 * r + 2;
    let mut dq = vec![0usize; cap];

    for line in 0..lines {
        let base = if vertical { line } else { line * w };
        let mut head = 0usize;
        let mut tail = 0usize;
        let mut count = 0usize;

        for k in 0..(len + r) {
            if k < len {
                let v = src[base + k * stride];
                while count > 0 {
                    let prev_tail = if tail == 0 { cap - 1 } else { tail - 1 };
                    let prev_v = src[base + dq[prev_tail] * stride];
                    let pop = if is_max { prev_v <= v } else { prev_v >= v };
                    if pop {
                        tail = prev_tail;
                        count -= 1;
                    } else {
                        break;
                    }
                }
                dq[tail] = k;
                tail = if tail + 1 == cap { 0 } else { tail + 1 };
                count += 1;
            }
            if k < r {
                continue;
            }
            let p = k - r;
            if p >= len {
                break;
            }
            let low = p.saturating_sub(r);
            while count > 0 && dq[head] < low {
                head = if head + 1 == cap { 0 } else { head + 1 };
                count -= 1;
            }
            dst[base + p * stride] = src[base + dq[head] * stride];
        }
    }
}

fn grey_close_field(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut tmp = vec![0.0f32; w * h];
    let mut out = vec![0.0f32; w * h];
    sliding_extreme(src, &mut tmp, w, h, r, false, true);
    sliding_extreme(&tmp, &mut out, w, h, r, true, true);
    sliding_extreme(&out, &mut tmp, w, h, r, false, false);
    sliding_extreme(&tmp, &mut out, w, h, r, true, false);
    out
}

struct IlluminationMap {
    sw: usize,
    sh: usize,
    map: Vec<f32>,
    inv: f32,
}

/// 1:1 port of `illuminationMap` in `scannerFilters.ts` (4x4 block average + box denoise
/// + morphological closing + content-aware normalized convolution).
fn illumination_map(gray: &[f32], w: usize, h: usize, sigma: f32) -> IlluminationMap {
    const DS: usize = 4;
    let sw = (w / DS).max(8);
    let sh = (h / DS).max(8);
    let mut small = vec![0.0f32; sw * sh];
    for y in 0..sh {
        let y0 = (y * DS).min(h.saturating_sub(1));
        let y1 = ((y + 1) * DS).min(h).max(y0 + 1);
        for x in 0..sw {
            let x0 = (x * DS).min(w.saturating_sub(1));
            let x1 = ((x + 1) * DS).min(w).max(x0 + 1);
            let mut sum = 0.0f32;
            let mut cnt = 0usize;
            for yy in y0..y1 {
                let row = yy * w;
                for xx in x0..x1 {
                    sum += gray[row + xx];
                    cnt += 1;
                }
            }
            small[y * sw + x] = sum / (cnt.max(1) as f32);
        }
    }

    let denoised = box_blur_channel(&small, sw, sh, 1);
    let close_r = (((w.min(h) as f32) / (DS as f32) / 22.0).round() as usize).max(3);
    let closed = grey_close_field(&denoised, sw, sh, close_r);

    let mut wmask = vec![0.0f32; sw * sh];
    let mut ym = vec![0.0f32; sw * sh];
    for i in 0..(sw * sh) {
        let m = if denoised[i] > closed[i] - 24.0 {
            1.0
        } else {
            0.0
        };
        wmask[i] = m;
        ym[i] = m * denoised[i];
    }

    let r_n = ((sigma / (DS as f32) / 2.0).round() as usize).max(2);
    let wsum1 = box_blur_channel(&wmask, sw, sh, r_n);
    let ysum1 = box_blur_channel(&ym, sw, sh, r_n);
    let wsum = box_blur_channel(&wsum1, sw, sh, r_n);
    let ysum = box_blur_channel(&ysum1, sw, sh, r_n);

    let mut map = vec![0.0f32; sw * sh];
    for i in 0..map.len() {
        map[i] = if wsum[i] > 0.15 {
            ysum[i] / wsum[i]
        } else {
            closed[i]
        };
    }

    IlluminationMap {
        sw,
        sh,
        map,
        inv: 1.0 / (DS as f32),
    }
}

#[inline]
fn sample_illumination(m: &IlluminationMap, fx: f32, fy: f32) -> f32 {
    let x0 = if fx < 0.0 {
        0
    } else {
        (fx.floor() as usize).min(m.sw - 1)
    };
    let y0 = if fy < 0.0 {
        0
    } else {
        (fy.floor() as usize).min(m.sh - 1)
    };
    let x1 = (x0 + 1).min(m.sw - 1);
    let y1 = (y0 + 1).min(m.sh - 1);
    let tx = (fx - (x0 as f32)).clamp(0.0, 1.0);
    let ty = (fy - (y0 as f32)).clamp(0.0, 1.0);
    let top = m.map[y0 * m.sw + x0] * (1.0 - tx) + m.map[y0 * m.sw + x1] * tx;
    let bot = m.map[y1 * m.sw + x0] * (1.0 - tx) + m.map[y1 * m.sw + x1] * tx;
    top * (1.0 - ty) + bot * ty
}

fn luma_plane(d: &[u8]) -> Vec<f32> {
    let n = d.len() / 4;
    let mut y = vec![0.0f32; n];
    for i in 0..n {
        y[i] = 0.299 * (d[i * 4] as f32)
            + 0.587 * (d[i * 4 + 1] as f32)
            + 0.114 * (d[i * 4 + 2] as f32);
    }
    y
}

fn unsharp_plane(plane: &mut [f32], w: usize, h: usize, amount: f32, sigma: f32, noise_floor: f32) {
    if amount <= 0.0 {
        return;
    }
    let blur = gauss_blur_channel(plane, w, h, sigma);
    for (p, &b) in plane.iter_mut().zip(blur.iter()) {
        let mut delta = *p - b;
        if delta > noise_floor {
            delta -= noise_floor;
        } else if delta < -noise_floor {
            delta += noise_floor;
        } else {
            continue;
        }
        *p = (*p + delta * amount).clamp(0.0, 255.0);
    }
}

#[inline]
fn resolution_scale(w: usize, h: usize) -> f32 {
    ((w.max(h) as f32) / 1200.0).clamp(1.0, 4.0)
}

/// 1:1 port of `sharpenPass` in `scannerFilters.ts` (luminance-only unsharp mask with noise floor),
/// scaled relative to the 1200px interactive preview so full-resolution exports sharpen stroke edges
/// rather than 1px sensor/JPEG grain.
fn sharpen_pass(d: &mut [u8], w: usize, h: usize, amount: f32) {
    if amount <= 0.0 || w < 3 || h < 3 {
        return;
    }
    let luma = luma_plane(d);
    let blur_r = (resolution_scale(w, h).round() as usize).clamp(1, 4);
    let blurred = box_blur_channel(&luma, w, h, blur_r);
    let gain = amount * 1.8;
    const NOISE_FLOOR: f32 = 3.5;
    for i in 0..(w * h) {
        let mut delta = luma[i] - blurred[i];
        if delta > NOISE_FLOOR {
            delta -= NOISE_FLOOR;
        } else if delta < -NOISE_FLOOR {
            delta += NOISE_FLOOR;
        } else {
            continue;
        }
        let add = delta * gain;
        let i4 = i * 4;
        d[i4] = clamp_byte((d[i4] as f32) + add);
        d[i4 + 1] = clamp_byte((d[i4 + 1] as f32) + add);
        d[i4 + 2] = clamp_byte((d[i4 + 2] as f32) + add);
    }
}

/// 1:1 port of `toneAdjust` in `scannerFilters.ts` (brightness / contrast / saturation sliders).
fn tone_adjust(d: &mut [u8], adj: ScanAdjustments) {
    let bright = (adj.brightness - 50.0) * 1.4;
    let contrast = 1.0 + (adj.contrast - 50.0) * 0.014;
    let sat = 1.0 + (adj.saturation - 50.0) * 0.02;
    let use_sat = (sat - 1.0).abs() > 0.01;
    if !use_sat && bright.abs() < 0.01 && (contrast - 1.0).abs() < 0.001 {
        return;
    }

    for px in d.chunks_exact_mut(4) {
        let mut r = px[0] as f32;
        let mut g = px[1] as f32;
        let mut b = px[2] as f32;
        if use_sat {
            let l = 0.299 * r + 0.587 * g + 0.114 * b;
            r = l + (r - l) * sat;
            g = l + (g - l) * sat;
            b = l + (b - l) * sat;
        }
        px[0] = clamp_byte((r - 128.0) * contrast + 128.0 + bright);
        px[1] = clamp_byte((g - 128.0) * contrast + 128.0 + bright);
        px[2] = clamp_byte((b - 128.0) * contrast + 128.0 + bright);
    }
}

/// GRAYSCALE — exact 1:1 port of `applyGrayFilter` (`scannerFilters.ts` lines 823–879).
fn apply_gray_filter(d: &mut [u8], w: usize, h: usize, user_sharpen: f32) {
    let res_scale = resolution_scale(w, h);
    let mut y_plane = luma_plane(d);
    if user_sharpen > 0.0 {
        unsharp_plane(&mut y_plane, w, h, user_sharpen * 0.4, 1.5 * res_scale, 3.0);
    }
    let sigma = ((w.min(h) as f32) / 8.0).max(30.0);
    let bg = illumination_map(&y_plane, w, h, sigma);
    let inv = bg.inv;

    for y in 0..h {
        let fy = (y as f32 + 0.5) * inv - 0.5;
        for x in 0..w {
            let i = y * w + x;
            let i4 = i * 4;
            let m = sample_illumination(&bg, (x as f32 + 0.5) * inv - 0.5, fy).max(24.0);
            let rho = y_plane[i] / m;
            let y_out = if rho >= 0.91 {
                let u = ((rho - 0.91) / 0.09).min(1.0);
                248.0 + u * 7.0
            } else {
                let t = (rho / 0.91).max(0.0);
                let t_dark = t.powf(1.52);
                let mut val = t_dark * 248.0;
                if val < 65.0 {
                    val = (val / 65.0).powf(1.25) * 65.0;
                }
                val
            };
            let byte_val = clamp_byte(y_out);
            d[i4] = byte_val;
            d[i4 + 1] = byte_val;
            d[i4 + 2] = byte_val;
        }
    }
    sharpen_pass(d, w, h, (0.42 + user_sharpen * 0.45).min(1.0));
}

/// SUPERSCAN — exact 1:1 port of `applySuperScanFilter` (`scannerFilters.ts` lines 895–952):
/// RGB -> YCbCr, two-scale noise-floored clarity on Y, regional illumination correction
/// (`BG_REF = 242`) with `sqrt(gain)` chroma preservation so colors stay true to the capture.
fn apply_superscan_filter(d: &mut [u8], w: usize, h: usize, user_sharpen: f32) {
    let n = w * h;
    let mut y_plane = vec![0.0f32; n];
    let mut cb = vec![0.0f32; n];
    let mut cr = vec![0.0f32; n];

    for i in 0..n {
        let r = d[i * 4] as f32;
        let g = d[i * 4 + 1] as f32;
        let b = d[i * 4 + 2] as f32;
        y_plane[i] = 0.299 * r + 0.587 * g + 0.114 * b;
        cb[i] = -0.168736 * r - 0.331264 * g + 0.5 * b;
        cr[i] = 0.5 * r - 0.418688 * g - 0.081312 * b;
    }

    // Estimate illumination map from unsharpened luma so edge overshoot cannot leak into lighting model
    let res_scale = resolution_scale(w, h);
    let sigma = ((w.min(h) as f32) / 10.0).max(30.0);
    let bg = illumination_map(&y_plane, w, h, sigma);

    // Two-scale clarity on luma only (chroma untouched -> no color fringing)
    unsharp_plane(
        &mut y_plane,
        w,
        h,
        0.32 + user_sharpen * 0.2,
        3.2 * res_scale,
        4.0,
    );
    unsharp_plane(
        &mut y_plane,
        w,
        h,
        0.85 + user_sharpen * 0.5,
        0.9 * res_scale,
        2.5,
    );

    const BG_REF: f32 = 242.0;
    let inv = bg.inv;
    for y in 0..h {
        let fy = (y as f32 + 0.5) * inv - 0.5;
        for x in 0..w {
            let i = y * w + x;
            let m = sample_illumination(&bg, (x as f32 + 0.5) * inv - 0.5, fy);
            let gain = (BG_REF / m.max(48.0)).clamp(0.85, 1.6);
            let mut yv = y_plane[i] * gain;
            if yv < BG_REF {
                let t = (yv / BG_REF).max(0.0);
                yv = BG_REF * t.powf(1.12);
            }
            let cg = gain.sqrt();
            let i4 = i * 4;
            d[i4] = clamp_byte(yv + 1.402 * cr[i] * cg);
            d[i4 + 1] = clamp_byte(yv - 0.344136 * cb[i] * cg - 0.714136 * cr[i] * cg);
            d[i4 + 2] = clamp_byte(yv + 1.772 * cb[i] * cg);
        }
    }

    sharpen_pass(d, w, h, (0.3 + user_sharpen * 0.4).min(1.0));
}

/// MAGIC — exact 1:1 port of `applyMagicFilter` (`scannerFilters.ts` lines 994–1176):
/// chroma-only 3x3 median denoise, global paper white-balance, per-channel cast removal,
/// smooth paper/ink tone crossfade, vibrant mid-tone saturation boost, and crisp unsharp mask.
fn apply_magic_filter(d: &mut [u8], w: usize, h: usize, user_sharpen: f32) {
    let res_scale = resolution_scale(w, h);
    let med_r = (res_scale.round() as isize).clamp(1, 3);
    let n = w * h;
    let mut ch0 = vec![0u8; n];
    let mut ch1 = vec![0u8; n];
    let mut ch2 = vec![0u8; n];
    for i in 0..n {
        ch0[i] = d[i * 4];
        ch1[i] = d[i * 4 + 1];
        ch2[i] = d[i * 4 + 2];
    }

    let med0 = median_blur(&ch0, w, h, med_r);
    let med1 = median_blur(&ch1, w, h, med_r);
    let med2 = median_blur(&ch2, w, h, med_r);
    for i in 0..n {
        let y_orig = 0.299 * (ch0[i] as f32) + 0.587 * (ch1[i] as f32) + 0.114 * (ch2[i] as f32);
        let y_med = 0.299 * (med0[i] as f32) + 0.587 * (med1[i] as f32) + 0.114 * (med2[i] as f32);
        let off = y_orig - y_med;
        ch0[i] = clamp_byte((med0[i] as f32) + off);
        ch1[i] = clamp_byte((med1[i] as f32) + off);
        ch2[i] = clamp_byte((med2[i] as f32) + off);
        d[i * 4] = ch0[i];
        d[i * 4 + 1] = ch1[i];
        d[i * 4 + 2] = ch2[i];
    }

    // Global paper white-balance on brightest ~8% of pixels (never darker than 150)
    let mut hist = [0u32; 256];
    for i in 0..n {
        let y = (0.299 * (ch0[i] as f32) + 0.587 * (ch1[i] as f32) + 0.114 * (ch2[i] as f32))
            as isize;
        hist[y.clamp(0, 255) as usize] += 1;
    }
    let mut acc = 0u32;
    let mut paper_level = 150.0f32;
    let target_acc = ((n as f32) * 0.08).ceil() as u32;
    for v in (150..=255).rev() {
        acc += hist[v];
        if acc >= target_acc {
            paper_level = v as f32;
            break;
        }
    }
    let mut r_sum = 0.0f64;
    let mut g_sum = 0.0f64;
    let mut b_sum = 0.0f64;
    let mut n_paper = 0usize;
    for i in 0..n {
        let r = ch0[i] as f32;
        let g = ch1[i] as f32;
        let b = ch2[i] as f32;
        if 0.299 * r + 0.587 * g + 0.114 * b >= paper_level {
            r_sum += r as f64;
            g_sum += g as f64;
            b_sum += b as f64;
            n_paper += 1;
        }
    }
    if (n_paper as f64) > (n as f64) * 0.01 {
        let r_mean = (r_sum / (n_paper as f64)) as f32;
        let g_mean = (g_sum / (n_paper as f64)) as f32;
        let b_mean = (b_sum / (n_paper as f64)) as f32;
        let y_paper = 0.299 * r_mean + 0.587 * g_mean + 0.114 * b_mean;
        let gain_r = (y_paper / r_mean.max(1.0)).clamp(0.78, 1.3);
        let gain_g = (y_paper / g_mean.max(1.0)).clamp(0.78, 1.3);
        let gain_b = (y_paper / b_mean.max(1.0)).clamp(0.78, 1.3);
        if (gain_r - 1.0).abs() > 0.004
            || (gain_g - 1.0).abs() > 0.004
            || (gain_b - 1.0).abs() > 0.004
        {
            for i in 0..n {
                let nr = clamp_byte((ch0[i] as f32) * gain_r);
                let ng = clamp_byte((ch1[i] as f32) * gain_g);
                let nb = clamp_byte((ch2[i] as f32) * gain_b);
                ch0[i] = nr;
                ch1[i] = ng;
                ch2[i] = nb;
                d[i * 4] = nr;
                d[i * 4 + 1] = ng;
                d[i * 4 + 2] = nb;
            }
        }
    }

    let y_plane = luma_plane(d);
    let sigma_c = ((w.min(h) as f32) / 8.0).max(35.0);
    let bg = illumination_map(&y_plane, w, h, sigma_c);

    let mut ys = y_plane.clone();
    unsharp_plane(
        &mut ys,
        w,
        h,
        0.7 + user_sharpen * 0.5,
        1.0 * res_scale,
        2.5,
    );

    let plane_of = |c: usize| -> Vec<f32> {
        let mut p = vec![0.0f32; n];
        for i in 0..n {
            p[i] = d[i * 4 + c] as f32;
        }
        p
    };
    let bg_r = illumination_map(&plane_of(0), w, h, sigma_c);
    let bg_g = illumination_map(&plane_of(1), w, h, sigma_c);
    let bg_b = illumination_map(&plane_of(2), w, h, sigma_c);
    let cast_gain = |m_y: f32, m_c: f32| -> f32 { (m_y / m_c.max(8.0)).clamp(0.6, 1.6) };

    let inv = bg.inv;
    for y in 0..h {
        let fy = (y as f32 + 0.5) * inv - 0.5;
        for x in 0..w {
            let i = y * w + x;
            let i4 = i * 4;
            let fx = (x as f32 + 0.5) * inv - 0.5;
            let m_raw = sample_illumination(&bg, fx, fy);
            let r_in = (d[i4] as f32) * cast_gain(m_raw, sample_illumination(&bg_r, fx, fy));
            let g_in = (d[i4 + 1] as f32) * cast_gain(m_raw, sample_illumination(&bg_g, fx, fy));
            let b_in = (d[i4 + 2] as f32) * cast_gain(m_raw, sample_illumination(&bg_b, fx, fy));
            let y_val = 0.299 * r_in + 0.587 * g_in + 0.114 * b_in;
            let m = m_raw.max(24.0);
            let rho = ys[i] / m;

            let t = (rho / 0.92).max(0.0);
            let mut y_content = t.powf(1.42) * 246.0;
            if y_content < 60.0 {
                y_content = (y_content / 60.0).powf(1.2) * 60.0;
            }
            let u = ((rho - 0.92) / 0.08).clamp(0.0, 1.0);
            let y_paper = 246.0 + u * 9.0;
            let w_paper = smooth01((rho - 0.88) / 0.08);
            let y_norm = y_content * (1.0 - w_paper) + y_paper * w_paper;

            let diff_r = r_in - y_val;
            let diff_g = g_in - y_val;
            let diff_b = b_in - y_val;

            let gain_y = y_norm / y_val.max(1.0);
            let paper_fade = ((255.0 - y_norm) / 22.0).clamp(0.0, 1.0);
            let orig_chroma = diff_r.abs().max(diff_g.abs()).max(diff_b.abs());
            let chroma_factor =
                (1.35 * gain_y.sqrt().clamp(0.85, 1.4) * paper_fade).min(1.25)
                    * (0.15 + 0.85 * smooth01((orig_chroma - 5.0) / 13.0));

            d[i4] = clamp_byte(y_norm + soft_chroma(diff_r * chroma_factor));
            d[i4 + 1] = clamp_byte(y_norm + soft_chroma(diff_g * chroma_factor));
            d[i4 + 2] = clamp_byte(y_norm + soft_chroma(diff_b * chroma_factor));
        }
    }
    sharpen_pass(d, w, h, (0.45 + user_sharpen * 0.55).min(1.0));
}

pub fn enhance_rgba_pixels(
    d: &mut [u8],
    w: usize,
    h: usize,
    filter: ScanFilterId,
    adj: ScanAdjustments,
) {
    if w < 2 || h < 2 || d.len() < w * h * 4 {
        return;
    }
    let user_sharpen = adj.sharpen / 100.0;
    match filter {
        ScanFilterId::Original => {
            if adj.is_neutral() {
                return;
            }
            if user_sharpen > 0.0 {
                sharpen_pass(d, w, h, (user_sharpen * 0.65).min(1.0));
            }
            tone_adjust(d, adj);
        }
        ScanFilterId::Superscan => {
            apply_superscan_filter(d, w, h, user_sharpen);
            tone_adjust(d, adj);
        }
        ScanFilterId::Magic => {
            apply_magic_filter(d, w, h, user_sharpen);
            tone_adjust(d, adj);
        }
        ScanFilterId::Gray => {
            apply_gray_filter(d, w, h, user_sharpen);
            tone_adjust(
                d,
                ScanAdjustments {
                    saturation: 50.0,
                    ..adj
                },
            );
        }
    }
}
