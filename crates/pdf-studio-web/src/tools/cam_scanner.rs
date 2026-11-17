//! 100% Pure-Rust Leptos 0.7 CSR WASM port of `CamScanner.tsx`, `CompressDialog.tsx`,
//! and `ScannerProgressBubble.tsx`.
//!
//! Powered directly by `pdf-studio-cv` (`detect_document_quad_rgba`, `warp_quad_rgba`,
//! `enhance_rgba_pixels`, `apply_erase_strokes_rgba`), `pdf-studio-orient`, and
//! `pdf-studio-export` (`build_pdf_from_pages`, `ZipBuilder`).

use crate::components::modal::Modal;
use crate::components::toast::use_toast;
use crate::icons::{Icon, IconKind};
use crate::pdf_interop::{
    auto_orient_image_bytes, close_pdf_document, download_bytes, encode_data_url,
    open_pdf_document, render_pdf_page_jpeg_bytes, sanitize_export_stem,
};
use crate::storage::{next_uid, now_ms};
use crate::supabase::{record_and_sync_activity, use_auth};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{ColorType, DynamicImage, ImageEncoder, RgbaImage};
use leptos::html;
use leptos::prelude::*;
use pdf_studio_core::archive_import::extract_zip_raw_entries;
use pdf_studio_core::types::{
    ActivityEntry, ActivityStatus, AppMode, ExtractionSettings, ScanMargin, ScanPageSize,
    ScanQualityPreset, ToolMode,
};
use pdf_studio_cv::edge_detector::{detect_document_quad_rgba, prepare_local_edges, LocalEdgeField};
use pdf_studio_cv::eraser::{apply_erase_strokes_rgba, EraseMode, ErasePoint, ScanEraseStroke};
use pdf_studio_cv::filters::{enhance_rgba_pixels, ScanAdjustments, ScanFilterId};
use pdf_studio_cv::warp::{is_sane_quad, warp_quad_rgba, Pt2, ScanQuad};
use pdf_studio_export::docx_writer::{build_docx_with_images_bytes, DocxImageBlock};
use pdf_studio_export::pdf_writer::{build_pdf_from_pages, PdfImagePage};
use pdf_studio_export::zip_writer::ZipBuilder;
use std::collections::HashMap;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::Clamped;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanExportFormat {
    Pdf,
    Jpg,
    Png,
    Docx,
}

impl ScanExportFormat {
    fn ext(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Jpg => "jpg",
            Self::Png => "png",
            Self::Docx => "docx",
        }
    }

    fn upper_label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Jpg => "JPG",
            Self::Png => "PNG",
            Self::Docx => "DOCX",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuadCorner {
    Tl,
    Tr,
    Br,
    Bl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuadEdge {
    Top,
    Right,
    Bottom,
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveCropHandle {
    Corner(QuadCorner),
    Edge(QuadEdge),
}

#[derive(Debug, Clone)]
enum CropDragState {
    Corner(QuadCorner),
    Edge {
        edge: QuadEdge,
        normal_x: f32,
        normal_y: f32,
        start_x: f32,
        start_y: f32,
        rect_w: f32,
        rect_h: f32,
        a_start: Pt2,
        b_start: Pt2,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressionSettings {
    pub quality: u8,     // 40..95
    pub scale: f32,      // 0.35..1.0
    pub max_edge: u32,   // 0 = uncapped
    pub level: u8,       // 0..100
    pub target_bytes: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
struct ProgressBubbleState {
    kind_import: bool,
    format_label: String,
    message: String,
    percent: u8,
    done: bool,
}

#[derive(Debug, Clone)]
struct ScanPageItem {
    id: String,
    _name: String,
    jpeg_bytes: Vec<u8>,
    width: u32,
    height: u32,
    thumb_url: String,
    rotation: u16, // 0 | 90 | 180 | 270
    quad: Option<ScanQuad>,
    auto_detected_quad: Option<ScanQuad>,
    crop_revision: u32,
    filter: ScanFilterId,
    adj: ScanAdjustments,
    eraser: Vec<ScanEraseStroke>,
}

const FULL_IMAGE_QUAD: ScanQuad = ScanQuad {
    tl: Pt2 { x: 0.0, y: 0.0 },
    tr: Pt2 { x: 1.0, y: 0.0 },
    br: Pt2 { x: 1.0, y: 1.0 },
    bl: Pt2 { x: 0.0, y: 1.0 },
};

const FILTER_META: [(ScanFilterId, &str, &str); 4] = [
    (
        ScanFilterId::Superscan,
        "SuperScan",
        "Whitens shadowed paper while keeping crisp dark ink and color highlights.",
    ),
    (
        ScanFilterId::Magic,
        "Magic Color",
        "Vibrant high-contrast document enhancement for notes, stamps, and diagrams.",
    ),
    (
        ScanFilterId::Gray,
        "Grayscale",
        "Clean office photocopy look with balanced illumination.",
    ),
    (
        ScanFilterId::Original,
        "Original",
        "Unfiltered capture with perspective correction and manual adjustments only.",
    ),
];

fn filter_label(f: ScanFilterId) -> &'static str {
    match f {
        ScanFilterId::Superscan => "SuperScan",
        ScanFilterId::Magic => "Magic Color",
        ScanFilterId::Gray => "Grayscale",
        ScanFilterId::Original => "Original",
    }
}

fn filter_hint(f: ScanFilterId) -> &'static str {
    for (id, _, hint) in FILTER_META {
        if id == f {
            return hint;
        }
    }
    ""
}

fn corner_get(q: &ScanQuad, c: QuadCorner) -> Pt2 {
    match c {
        QuadCorner::Tl => q.tl,
        QuadCorner::Tr => q.tr,
        QuadCorner::Br => q.br,
        QuadCorner::Bl => q.bl,
    }
}

fn corner_set(q: &mut ScanQuad, c: QuadCorner, pt: Pt2) {
    match c {
        QuadCorner::Tl => q.tl = pt,
        QuadCorner::Tr => q.tr = pt,
        QuadCorner::Br => q.br = pt,
        QuadCorner::Bl => q.bl = pt,
    }
}

fn edge_corners(edge: QuadEdge) -> (QuadCorner, QuadCorner) {
    match edge {
        QuadEdge::Top => (QuadCorner::Tl, QuadCorner::Tr),
        QuadEdge::Right => (QuadCorner::Tr, QuadCorner::Br),
        QuadEdge::Bottom => (QuadCorner::Br, QuadCorner::Bl),
        QuadEdge::Left => (QuadCorner::Bl, QuadCorner::Tl),
    }
}

fn same_quad(a: &ScanQuad, b: &ScanQuad) -> bool {
    (a.tl.x - b.tl.x).abs() < 1e-4
        && (a.tl.y - b.tl.y).abs() < 1e-4
        && (a.tr.x - b.tr.x).abs() < 1e-4
        && (a.tr.y - b.tr.y).abs() < 1e-4
        && (a.br.x - b.br.x).abs() < 1e-4
        && (a.br.y - b.br.y).abs() < 1e-4
        && (a.bl.x - b.bl.x).abs() < 1e-4
        && (a.bl.y - b.bl.y).abs() < 1e-4
}

fn rotate_quad(quad: &ScanQuad, cw_steps: i32) -> ScanQuad {
    let steps = cw_steps.rem_euclid(4);
    if steps == 0 {
        return *quad;
    }
    if steps == 2 {
        return ScanQuad {
            tl: Pt2 {
                x: 1.0 - quad.br.x,
                y: 1.0 - quad.br.y,
            },
            tr: Pt2 {
                x: 1.0 - quad.bl.x,
                y: 1.0 - quad.bl.y,
            },
            br: Pt2 {
                x: 1.0 - quad.tl.x,
                y: 1.0 - quad.tl.y,
            },
            bl: Pt2 {
                x: 1.0 - quad.tr.x,
                y: 1.0 - quad.tr.y,
            },
        };
    }
    let map = |p: Pt2| -> Pt2 {
        if steps == 1 {
            Pt2 {
                x: 1.0 - p.y,
                y: p.x,
            }
        } else {
            Pt2 {
                x: p.y,
                y: 1.0 - p.x,
            }
        }
    };
    let tl = map(quad.tl);
    let tr = map(quad.tr);
    let br = map(quad.br);
    let bl = map(quad.bl);
    if steps == 1 {
        ScanQuad {
            tl: bl,
            tr: tl,
            br: tr,
            bl: br,
        }
    } else {
        ScanQuad {
            tl: tr,
            tr: br,
            br: bl,
            bl: tl,
        }
    }
}

fn rotate_erase_strokes(strokes: &[ScanEraseStroke], cw_steps: i32) -> Vec<ScanEraseStroke> {
    let steps = cw_steps.rem_euclid(4);
    if steps == 0 {
        return strokes.to_vec();
    }
    strokes
        .iter()
        .map(|s| ScanEraseStroke {
            mode: s.mode,
            feather: s.feather,
            pts: s
                .pts
                .iter()
                .map(|p| {
                    let (nx, ny) = match steps {
                        1 => (1.0 - p.y, p.x),
                        2 => (1.0 - p.x, 1.0 - p.y),
                        _ => (p.y, 1.0 - p.x),
                    };
                    ErasePoint {
                        x: nx,
                        y: ny,
                        r: p.r,
                        feather: p.feather,
                    }
                })
                .collect(),
        })
        .collect()
}

fn settings_for_level(level: u8, base_quality: u8, is_png: bool) -> CompressionSettings {
    let l = level.min(100);
    if is_png {
        return CompressionSettings {
            quality: 100,
            scale: 1.0 - (0.5 * (l as f32)) / 100.0,
            max_edge: 0,
            level: l,
            target_bytes: None,
        };
    }
    let min_q = 72.0f32;
    let bq = (base_quality.clamp(45, 96)) as f32;
    let q = (bq - ((bq - min_q).max(0.0) * (l as f32)) / 100.0)
        .round()
        .clamp(45.0, 96.0) as u8;
    let max_edge = if l <= 30 {
        0
    } else {
        (4200.0 - (2400.0 * ((l - 30) as f32)) / 70.0)
            .round()
            .max(900.0) as u32
    };
    CompressionSettings {
        quality: q,
        scale: 1.0,
        max_edge,
        level: l,
        target_bytes: None,
    }
}

fn effective_scale(comp: &CompressionSettings, long_edge: u32) -> f32 {
    let cap_scale = if comp.max_edge > 0 && long_edge > comp.max_edge {
        (comp.max_edge as f32) / (long_edge as f32)
    } else {
        1.0
    };
    comp.scale.min(cap_scale).clamp(0.15, 1.0)
}

fn format_bytes_human(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", (bytes as f64) / (1024.0 * 1024.0))
    } else {
        format!("{} KB", ((bytes as f64) / 1024.0).round().max(1.0) as usize)
    }
}

async fn yield_browser_paint() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(win) = web_sys::window() {
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0);
        } else {
            let _ = resolve.call0(&wasm_bindgen::JsValue::NULL);
        }
    });
    let _ = JsFuture::from(promise).await;
}

/// Decodes rotated source RGBA buffer capped to `max_edge` (0 = full resolution).
fn decode_rotated_rgba(
    jpeg_bytes: &[u8],
    rotation: u16,
    max_edge: u32,
) -> Result<(Vec<u8>, u32, u32), String> {
    let mut img =
        image::load_from_memory(jpeg_bytes).map_err(|e| format!("Image decode error: {e}"))?;
    img = match rotation % 360 {
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => img,
    };
    let (w, h) = (img.width(), img.height());
    let long = w.max(h);
    if max_edge > 0 && long > max_edge {
        let scale = (max_edge as f32) / (long as f32);
        let nw = ((w as f32) * scale).round().max(8.0) as u32;
        let nh = ((h as f32) * scale).round().max(8.0) as u32;
        img = img.resize_exact(nw, nh, FilterType::Triangle);
    }
    let rgba = img.to_rgba8();
    let (rw, rh) = rgba.dimensions();
    Ok((rgba.into_raw(), rw, rh))
}

/// Runs the complete Pure-Rust CamScanner pipeline on `page`:
/// decode -> rotate -> perspective warp -> filter/adjustments -> stain eraser.
/// Returns `(final_rgba, pre_erase_rgba, width, height)`.
fn render_scan_page_rgba(
    page: &ScanPageItem,
    show_raw: bool,
    max_edge: u32,
) -> Result<(Vec<u8>, Vec<u8>, u32, u32), String> {
    let (src_rgba, sw, sh) = decode_rotated_rgba(&page.jpeg_bytes, page.rotation, max_edge)?;
    let (mut buf, w, h) = if !show_raw {
        if let Some(ref q) = page.quad {
            if !same_quad(q, &FULL_IMAGE_QUAD) && is_sane_quad(q) {
                let (warped, ww, wh) = warp_quad_rgba(&src_rgba, sw as usize, sh as usize, q, None);
                (warped, ww as u32, wh as u32)
            } else {
                (src_rgba, sw, sh)
            }
        } else {
            (src_rgba, sw, sh)
        }
    } else {
        (src_rgba, sw, sh)
    };

    enhance_rgba_pixels(&mut buf, w as usize, h as usize, page.filter, page.adj);
    let pre_erase = buf.clone();
    if !show_raw && !page.eraser.is_empty() {
        apply_erase_strokes_rgba(
            &mut buf,
            Some(&pre_erase),
            w as usize,
            h as usize,
            &page.eraser,
        );
    }
    Ok((buf, pre_erase, w, h))
}

fn encode_rgba_jpeg(rgba: &[u8], w: u32, h: u32, quality: u8) -> Result<Vec<u8>, String> {
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for px in rgba.chunks_exact(4) {
        rgb.push(px[0]);
        rgb.push(px[1]);
        rgb.push(px[2]);
    }
    let mut out = Vec::new();
    let mut enc = JpegEncoder::new_with_quality(&mut out, quality.clamp(15, 100));
    enc.encode(&rgb, w, h, ColorType::Rgb8.into())
        .map_err(|e| format!("JPEG encode failed: {e}"))?;
    Ok(out)
}

fn encode_rgba_png(rgba: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let enc = PngEncoder::new(&mut out);
    enc.write_image(rgba, w, h, ColorType::Rgba8.into())
        .map_err(|e| format!("PNG encode failed: {e}"))?;
    Ok(out)
}

fn make_thumbnail_data_url(jpeg_bytes: &[u8], max_edge: u32) -> String {
    if let Ok((rgba, w, h)) = decode_rotated_rgba(jpeg_bytes, 0, max_edge) {
        if let Ok(jpg) = encode_rgba_jpeg(&rgba, w, h, 80) {
            return encode_data_url("image/jpeg", &jpg);
        }
    }
    encode_data_url("image/jpeg", jpeg_bytes)
}

fn detect_quad_for_bytes(jpeg_bytes: &[u8], rotation: u16) -> Option<ScanQuad> {
    let (rgba, w, h) = decode_rotated_rgba(jpeg_bytes, rotation, 720).ok()?;
    let spread = detect_document_quad_rgba(&rgba, w as usize, h as usize);
    if is_sane_quad(&spread.full_quad) {
        Some(spread.full_quad)
    } else {
        None
    }
}

fn render_filter_thumbnails(page: &ScanPageItem) -> HashMap<ScanFilterId, String> {
    let mut map = HashMap::new();
    let Ok((src_rgba, sw, sh)) = decode_rotated_rgba(&page.jpeg_bytes, page.rotation, 160) else {
        return map;
    };
    let (warped, w, h) = if let Some(ref q) = page.quad {
        if !same_quad(q, &FULL_IMAGE_QUAD) && is_sane_quad(q) {
            let (wp, ww, wh) = warp_quad_rgba(&src_rgba, sw as usize, sh as usize, q, None);
            (wp, ww as u32, wh as u32)
        } else {
            (src_rgba, sw, sh)
        }
    } else {
        (src_rgba, sw, sh)
    };

    for (fid, _, _) in FILTER_META {
        let mut buf = warped.clone();
        enhance_rgba_pixels(
            &mut buf,
            w as usize,
            h as usize,
            fid,
            ScanAdjustments::default(),
        );
        if let Ok(jpg) = encode_rgba_jpeg(&buf, w, h, 78) {
            map.insert(fid, encode_data_url("image/jpeg", &jpg));
        }
    }
    map
}

fn paint_rgba_to_canvas(canvas: &web_sys::HtmlCanvasElement, rgba: &[u8], w: u32, h: u32) {
    if w == 0 || h == 0 || rgba.len() < (w * h * 4) as usize {
        return;
    }
    canvas.set_width(w);
    canvas.set_height(h);
    if let Ok(Some(ctx_obj)) = canvas.get_context("2d") {
        if let Ok(ctx) = ctx_obj.dyn_into::<web_sys::CanvasRenderingContext2d>() {
            if let Ok(img_data) =
                web_sys::ImageData::new_with_u8_clamped_array_and_sh(Clamped(rgba), w, h)
            {
                let _ = ctx.put_image_data(&img_data, 0.0, 0.0);
            }
        }
    }
    fit_canvas_display(canvas);
}

fn fit_canvas_display(canvas: &web_sys::HtmlCanvasElement) {
    let cw = canvas.width() as f64;
    let ch = canvas.height() as f64;
    if cw <= 0.0 || ch <= 0.0 {
        return;
    }
    let Some(frame) = canvas.parent_element() else {
        return;
    };
    let Some(wrap) = frame.parent_element() else {
        return;
    };
    let rect = wrap.get_bounding_client_rect();
    let avail_w = (rect.width() - 24.0).max(140.0);
    let avail_h = (rect.height() - 24.0).max(160.0);
    let scale = (avail_w / cw).min(avail_h / ch);
    let disp_w = (cw * scale).floor().max(80.0);
    let disp_h = (ch * scale).floor().max(80.0);
    if let Ok(html_canvas) = canvas.clone().dyn_into::<web_sys::HtmlElement>() {
        let style = html_canvas.style();
        let _ = style.set_property("width", &format!("{disp_w}px"));
        let _ = style.set_property("height", &format!("{disp_h}px"));
    }
}

fn base_jpeg_quality(settings: &ExtractionSettings) -> u8 {
    match settings
        .scan_quality_preset
        .unwrap_or(ScanQualityPreset::Balanced)
    {
        ScanQualityPreset::Small => 66,
        ScanQualityPreset::Balanced => 80,
        ScanQualityPreset::Best => 92,
        ScanQualityPreset::Custom => settings.scan_quality.unwrap_or(80).clamp(40, 96),
    }
}

fn margin_points(margin: ScanMargin) -> f32 {
    match margin {
        ScanMargin::None => 0.0,
        ScanMargin::Small => 12.0,
        ScanMargin::Normal => 24.0,
    }
}

/* --------------------------------------------------------------------------
   Subcomponent: ScannerProgressBubble
   -------------------------------------------------------------------------- */

#[component]
fn ScannerProgressBubble(progress: RwSignal<Option<ProgressBubbleState>>) -> impl IntoView {
    view! {
        {move || progress.get().map(|p| {
            let title = if p.done {
                if p.kind_import {
                    "Import complete".to_string()
                } else {
                    format!("{} export complete", p.format_label)
                }
            } else if p.kind_import {
                "Importing documents".to_string()
            } else {
                format!("Exporting {}", p.format_label)
            };
            view! {
                <div class="scanner-export-top-bubble animate-fadeIn" role="status" aria-live="polite">
                    <div class="scanner-export-top-bubble-inner">
                        <div class="scanner-export-top-bubble-icon">
                            {if p.done {
                                view! { <Icon kind=IconKind::Check size=18 class="text-accent" /> }.into_any()
                            } else {
                                view! { <Icon kind=IconKind::Loader2 size=18 class="spin text-accent" /> }.into_any()
                            }}
                        </div>
                        <div class="scanner-export-top-bubble-main">
                            <div class="scanner-export-top-bubble-row">
                                <span class="scanner-export-top-bubble-title">
                                    {title.clone()}
                                    {(!p.done).then(|| view! {
                                        <span class="scanner-loading-dots" aria-hidden="true">
                                            <span>"."</span><span>"."</span><span>"."</span>
                                        </span>
                                    })}
                                </span>
                                <span class="scanner-export-top-bubble-pct">{format!("{}%", p.percent)}</span>
                            </div>
                            <div class="scanner-export-top-bubble-msg">{p.message}</div>
                            <div
                                class="scanner-export-top-bubble-track"
                                role="progressbar"
                                aria-label=title
                                aria-valuenow=p.percent.to_string()
                                aria-valuemin="0"
                                aria-valuemax="100"
                            >
                                <div class="scanner-export-top-bubble-bar" style=format!("width: {}%;", p.percent) />
                            </div>
                        </div>
                    </div>
                </div>
            }
        })}
    }
}

/* --------------------------------------------------------------------------
   Subcomponent: CompressDialog
   -------------------------------------------------------------------------- */

#[component]
fn CropMagnifier(
    rgba_source: Signal<Option<(Vec<u8>, u32, u32)>>,
    point: Signal<Option<Pt2>>,
) -> impl IntoView {
    let mag_canvas_ref = NodeRef::<html::Canvas>::new();

    Effect::new(move |_| {
        let Some(pt) = point.get() else {
            return;
        };
        let Some((rgba, w, h)) = rgba_source.get() else {
            return;
        };
        let Some(canvas) = mag_canvas_ref.get() else {
            return;
        };
        if w == 0 || h == 0 || rgba.len() < (w as usize) * (h as usize) * 4 {
            return;
        }
        let patch = ((w.min(h) as f32) / 14.0).clamp(36.0, 96.0);
        let cx = pt.x * (w as f32);
        let cy = pt.y * (h as f32);
        let half = patch * 0.5;
        let mut out = vec![52u8; 256 * 256 * 4];
        for oy in 0..256usize {
            let sy = (cy - half + ((oy as f32) + 0.5) * (patch / 256.0)).round() as isize;
            for ox in 0..256usize {
                let sx = (cx - half + ((ox as f32) + 0.5) * (patch / 256.0)).round() as isize;
                let dst = (oy * 256 + ox) * 4;
                if sx >= 0 && sy >= 0 && sx < (w as isize) && sy < (h as isize) {
                    let src = ((sy as usize) * (w as usize) + (sx as usize)) * 4;
                    out[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
                } else {
                    out[dst..dst + 4].copy_from_slice(&[52, 52, 59, 255]);
                }
            }
        }
        if let Some(ctx) = canvas
            .get_context("2d")
            .ok()
            .flatten()
            .and_then(|c| c.dyn_into::<web_sys::CanvasRenderingContext2d>().ok())
        {
            if let Ok(img_data) =
                web_sys::ImageData::new_with_u8_clamped_array_and_sh(Clamped(&out), 256, 256)
            {
                let _ = ctx.put_image_data(&img_data, 0.0, 0.0);
            }
        }
    });

    view! {
        {move || point.get().map(|pt| {
            let h_pos = if pt.x > 0.5 { "at-left" } else { "at-right" };
            let v_pos = if pt.y > 0.5 { "at-top" } else { "at-bottom" };
            view! {
                <div
                    class=format!("scanner-crop-magnifier {h_pos} {v_pos}")
                    role="img"
                    aria-label="Magnified original page boundary; crosshair marks the selected corner"
                >
                    <canvas node_ref=mag_canvas_ref width="256" height="256" aria-hidden="true" />
                    <span class="scanner-magnifier-crosshair" aria-hidden="true" />
                    <span class="scanner-magnifier-label">"Precision view"</span>
                </div>
            }
        })}
    }
}

#[component]
fn CompressDialog(
    format: ScanExportFormat,
    base_quality: u8,
    current: Option<CompressionSettings>,
    pages: Vec<ScanPageItem>,
    on_apply: Callback<Option<CompressionSettings>>,
    on_close: Callback<()>,
) -> impl IntoView {
    let is_png = format == ScanExportFormat::Png;
    let level = RwSignal::new(current.map(|c| c.level).unwrap_or(40));
    let target_value = RwSignal::new(
        current
            .and_then(|c| c.target_bytes)
            .map(|b| format!("{}", (b / 1024).max(1)))
            .unwrap_or_default(),
    );
    let unit_mb = RwSignal::new(false);
    let note = RwSignal::new(String::new());

    // Measure sample pages synchronously in pure Rust WASM (capped at 1200px sample, weighted to full res)
    let page_count = pages.len().max(1);
    let sample_indices: Vec<usize> = if pages.len() <= 2 {
        (0..pages.len()).collect()
    } else {
        vec![0, pages.len() / 2, pages.len() - 1]
    };

    let sample_buffers: Vec<(Vec<u8>, u32, u32, f32, u32)> = sample_indices
        .iter()
        .filter_map(|&idx| {
            let p = pages.get(idx)?;
            let (rgba, w, h) = render_scan_page_rgba(p, false, 1100)
                .ok()
                .map(|(buf, _, w, h)| (buf, w, h))?;
            let full_long = p.width.max(p.height).max(w.max(h));
            let sample_long = w.max(h).max(1);
            let weight = ((full_long as f32) / (sample_long as f32)).powi(2).max(1.0);
            Some((rgba, w, h, weight, full_long))
        })
        .collect();

    let estimate_for = move |comp: CompressionSettings| -> usize {
        if sample_buffers.is_empty() {
            return 0;
        }
        let mut sum = 0usize;
        for (rgba, w, h, weight, full_long) in &sample_buffers {
            let full_sc = effective_scale(&comp, *full_long);
            let samp_sc = (full_sc * weight.sqrt()).clamp(0.15, 1.0);
            let (enc_rgba, ew, eh) = if samp_sc < 0.995 {
                if let Some(img) = RgbaImage::from_raw(*w, *h, rgba.clone()) {
                    let nw = ((*w as f32) * samp_sc).round().max(8.0) as u32;
                    let nh = ((*h as f32) * samp_sc).round().max(8.0) as u32;
                    let resized = DynamicImage::ImageRgba8(img)
                        .resize_exact(nw, nh, FilterType::Triangle)
                        .to_rgba8();
                    let (rw, rh) = resized.dimensions();
                    (resized.into_raw(), rw, rh)
                } else {
                    (rgba.clone(), *w, *h)
                }
            } else {
                (rgba.clone(), *w, *h)
            };
            let encoded_len = if is_png {
                encode_rgba_png(&enc_rgba, ew, eh).map(|b| b.len()).unwrap_or(0)
            } else {
                encode_rgba_jpeg(&enc_rgba, ew, eh, comp.quality)
                    .map(|b| b.len())
                    .unwrap_or(0)
            };
            let scale_ratio = if samp_sc > 0.0 {
                (*weight) * (full_sc / samp_sc).powi(2)
            } else {
                1.0
            };
            sum += ((encoded_len as f32) * scale_ratio.max(0.2)) as usize;
        }
        (sum * page_count) / sample_buffers.len().max(1)
    };

    let est_base = estimate_for.clone();
    let original_bytes = est_base(CompressionSettings {
        quality: base_quality,
        scale: 1.0,
        max_edge: 0,
        level: 0,
        target_bytes: None,
    });

    let est_slider = estimate_for.clone();
    let estimate_bytes = Signal::derive(move || {
        est_slider(settings_for_level(level.get(), base_quality, is_png))
    });

    let parsed_target_bytes = Signal::derive(move || -> Option<usize> {
        let raw = target_value.get();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let val: f64 = trimmed.parse().ok()?;
        if !val.is_finite() || val <= 0.0 {
            return None;
        }
        let mult = if unit_mb.get() { 1024.0 * 1024.0 } else { 1024.0 };
        Some((val * mult).round() as usize)
    });

    let est_apply = estimate_for;
    let handle_apply = move |_| {
        if let Some(target_b) = parsed_target_bytes.get() {
            // Binary search level 0..100 for closest <= target_b
            let mut best = settings_for_level(100, base_quality, is_png);
            let mut lo = 0u8;
            let mut hi = 100u8;
            while lo <= hi {
                let mid = lo + (hi - lo) / 2;
                let cand = settings_for_level(mid, base_quality, is_png);
                let sz = est_apply(cand);
                if sz <= target_b {
                    best = cand;
                    if mid == 0 {
                        break;
                    }
                    hi = mid - 1;
                } else {
                    if mid == 100 {
                        // Even level 100 is larger; add extra downscale factor
                        let ratio = ((target_b as f32) / (sz.max(1) as f32)).sqrt().clamp(0.25, 0.95);
                        best.scale = (best.scale * ratio).clamp(0.25, 1.0);
                        break;
                    }
                    lo = mid + 1;
                }
            }
            best.target_bytes = Some(target_b);
            on_apply.run(Some(best));
        } else {
            on_apply.run(Some(settings_for_level(level.get(), base_quality, is_png)));
        }
    };

    let has_current = current.is_some();

    view! {
        <Modal
            title="Compress"
            eyebrow="On-device"
            close_label="Close compression"
            width="sm"
            class_name="compress-modal"
            on_close=on_close
            footer=Box::new(move || view! {
                {has_current.then(|| view! {
                    <button type="button" class="btn secondary btn-sm" on:click=move |_| on_apply.run(None)>
                        "Remove compression"
                    </button>
                })}
                <button type="button" class="btn secondary btn-sm" on:click=move |_| on_close.run(())>
                    "Cancel"
                </button>
                <button
                    type="button"
                    class="btn primary btn-sm"
                    disabled=move || !target_value.get().trim().is_empty() && parsed_target_bytes.get().is_none()
                    on:click=handle_apply.clone()
                >
                    "Apply"
                </button>
            }.into_any())
        >
            <p class="compress-intro">
                "Compression runs entirely in your browser in pure Rust WASM. No AI and no uploads. Pages keep their resolution and sharpness as long as possible."
            </p>
            <div class="compress-grid">
                <div class="compress-sizes">
                    <span>
                        "Current: "
                        <strong>{format!("≈ {}", format_bytes_human(original_bytes))}</strong>
                    </span>
                    <span>
                        {move || {
                            if let Some(tb) = parsed_target_bytes.get() {
                                view! {
                                    <>
                                        "Target: "
                                        <strong>{format!("≈ {}", format_bytes_human(tb))}</strong>
                                    </>
                                }.into_any()
                            } else {
                                let est = estimate_bytes.get();
                                let saved = if original_bytes > 0 && est < original_bytes {
                                    ((1.0 - (est as f64) / (original_bytes as f64)) * 100.0).round() as usize
                                } else {
                                    0
                                };
                                view! {
                                    <>
                                        "After: "
                                        <strong>{format!("≈ {}", format_bytes_human(est))}</strong>
                                        {(saved > 0).then(|| format!(" (−{saved}%)"))}
                                    </>
                                }.into_any()
                            }
                        }}
                    </span>
                </div>

                <div class="compress-field">
                    <label class="compress-field-head" for="scanner-compression-level">
                        <span>"Compression level"</span>
                        <span>
                            {move || {
                                if parsed_target_bytes.get().is_some() {
                                    "Set by target size".to_string()
                                } else {
                                    let l = level.get();
                                    let tier = if l < 25 {
                                        "Light"
                                    } else if l < 60 {
                                        "Balanced"
                                    } else if l < 85 {
                                        "Strong"
                                    } else {
                                        "Maximum"
                                    };
                                    format!("{tier} · {l}%")
                                }
                            }}
                        </span>
                    </label>
                    <input
                        id="scanner-compression-level"
                        type="range"
                        min="0"
                        max="100"
                        step="1"
                        class="compress-range"
                        prop:value=move || level.get().to_string()
                        on:input=move |ev| {
                            note.set(String::new());
                            target_value.set(String::new());
                            if let Ok(v) = event_target_value(&ev).parse::<u8>() {
                                level.set(v.min(100));
                            }
                        }
                    />
                    <input
                        type="number"
                        min="0"
                        max="100"
                        step="1"
                        aria-label="Compression percentage"
                        class="compress-target-input"
                        prop:value=move || level.get().to_string()
                        on:input=move |ev| {
                            note.set(String::new());
                            target_value.set(String::new());
                            let v = event_target_value(&ev).parse::<i32>().unwrap_or(0).clamp(0, 100) as u8;
                            level.set(v);
                        }
                    />
                </div>

                <div class="compress-field">
                    <span>"Or set a custom target size"</span>
                    <div class="compress-target">
                        <input
                            type="number"
                            step="any"
                            inputmode="decimal"
                            placeholder="e.g. 500"
                            aria-label="Target size"
                            class="compress-target-input"
                            prop:value=move || target_value.get()
                            on:input=move |ev| {
                                note.set(String::new());
                                target_value.set(event_target_value(&ev));
                            }
                        />
                        <select
                            aria-label="Size unit"
                            on:change=move |ev| {
                                note.set(String::new());
                                unit_mb.set(event_target_value(&ev) == "MB");
                            }
                        >
                            <option value="KB" selected=move || !unit_mb.get()>"KB"</option>
                            <option value="MB" selected=move || unit_mb.get()>"MB"</option>
                        </select>
                    </div>
                    {move || parsed_target_bytes.get().map(|_| view! {
                        <span class="compress-hint">
                            "Custom targets adjust quality and resolution automatically. File sizes are approximate."
                        </span>
                    })}
                </div>

                {is_png.then(|| view! {
                    <p class="compress-hint">
                        "PNG is lossless, so only resolution is reduced. Choose PDF or JPG for the best savings."
                    </p>
                })}
            </div>
        </Modal>
    }
}

/* --------------------------------------------------------------------------
   Main Component: CamScanner
   -------------------------------------------------------------------------- */

#[component]
pub fn CamScanner(
    settings: RwSignal<ExtractionSettings>,
    on_change_mode: Callback<AppMode>,
) -> impl IntoView {
    let toast = use_toast();
    let auth = use_auth();

    let pages = RwSignal::new(Vec::<ScanPageItem>::new());
    let active_id = RwSignal::new(Option::<String>::None);
    let doc_name = RwSignal::new("Scanned Document".to_string());
    let rename_open = RwSignal::new(false);
    let rename_draft = RwSignal::new(String::new());

    // Modes & overlays
    let camera_active = RwSignal::new(false);
    let camera_error = RwSignal::new(Option::<String>::None);
    let camera_stream = RwSignal::new(Option::<SendWrapperStream>::None);
    let arranging = RwSignal::new(false);
    let arrange_selected_id = RwSignal::new(Option::<String>::None);
    let drag_index = RwSignal::new(Option::<usize>::None);
    let over_index = RwSignal::new(Option::<usize>::None);
    let landing_drag_over = RwSignal::new(false);
    let editor_drag_over = RwSignal::new(false);
    let sheet_open = RwSignal::new(false);

    // Export & compression
    let export_menu_open = RwSignal::new(false);
    let export_format = RwSignal::new(ScanExportFormat::Pdf);
    let compress_open = RwSignal::new(false);
    let compression = RwSignal::new(Option::<CompressionSettings>::None);
    let busy = RwSignal::new(Option::<String>::None);
    let progress = RwSignal::new(Option::<ProgressBubbleState>::None);

    // Crop mode state
    let crop_mode = RwSignal::new(false);
    let crop_draft = RwSignal::new(FULL_IMAGE_QUAD);
    let crop_manual = RwSignal::new(false);
    let edge_snapping = RwSignal::new(true);
    let active_handle = RwSignal::new(Option::<ActiveCropHandle>::None);
    let snapped_corner = RwSignal::new(Option::<QuadCorner>::None);
    let crop_drag = RwSignal::new(Option::<CropDragState>::None);
    let local_edge_field = RwSignal::new(Option::<LocalEdgeField>::None);

    // Clean-up / Stain Eraser mode state
    let erase_mode = RwSignal::new(false);
    let cleanup_brush = RwSignal::new(EraseMode::Erase);
    let brush_px = RwSignal::new(22u32);
    let brush_hardness = RwSignal::new(0.65f32);
    let feather_popover_open = RwSignal::new(false);
    let zoom_pct = RwSignal::new(1.0f32);
    let erase_redo_stacks = RwSignal::new(HashMap::<String, Vec<ScanEraseStroke>>::new());
    let stroke_draft = RwSignal::new(Option::<ScanEraseStroke>::None);
    let ring_style = RwSignal::new("opacity: 0;".to_string());

    // Cached preview buffers for instant real-time erase dabs
    let cached_live_rgba = RwSignal::new(Option::<(Vec<u8>, Vec<u8>, u32, u32)>::None);
    let filter_thumbs = RwSignal::new(HashMap::<ScanFilterId, String>::new());

    // DOM NodeRefs
    let file_input_ref = NodeRef::<html::Input>::new();
    let camera_file_input_ref = NodeRef::<html::Input>::new();
    let video_ref = NodeRef::<html::Video>::new();
    let preview_canvas_ref = NodeRef::<html::Canvas>::new();
    let crop_layer_ref = NodeRef::<html::Div>::new();
    let erase_layer_ref = NodeRef::<html::Div>::new();

    let active_page = Signal::derive(move || {
        let list = pages.get();
        let target = active_id.get();
        target
            .and_then(|id| list.iter().find(|p| p.id == id).cloned())
            .or_else(|| list.first().cloned())
    });

    let active_page_index = Signal::derive(move || {
        let list = pages.get();
        let aid = active_page.get().map(|p| p.id);
        aid.and_then(|id| list.iter().position(|p| p.id == id))
            .unwrap_or(0)
    });

    // Stop camera tracks cleanly
    let stop_camera = move || {
        if let Some(wrapper) = camera_stream.get_untracked() {
            let tracks = wrapper.0.get_tracks();
            for i in 0..tracks.length() {
                if let Ok(track) = tracks.get(i).dyn_into::<web_sys::MediaStreamTrack>() {
                    track.stop();
                }
            }
        }
        if let Some(video) = video_ref.get_untracked() {
            video.set_src_object(None);
        }
        camera_stream.set(None);
        camera_active.set(false);
    };

    on_cleanup(move || {
        stop_camera();
    });

    let start_camera = move || {
        camera_error.set(None);
        let Some(win) = web_sys::window() else {
            return;
        };
        let Ok(media_devices) = win.navigator().media_devices() else {
            camera_error.set(Some(
                "This browser does not support camera capture. Upload images or a PDF instead."
                    .to_string(),
            ));
            return;
        };

        let constraints = web_sys::MediaStreamConstraints::new();
        constraints.set_audio(&wasm_bindgen::JsValue::FALSE);
        let video_cfg = js_sys::Object::new();
        let _ = js_sys::Reflect::set(
            &video_cfg,
            &wasm_bindgen::JsValue::from_str("facingMode"),
            &wasm_bindgen::JsValue::from_str("environment"),
        );
        constraints.set_video(&video_cfg);

        let Ok(promise) = media_devices.get_user_media_with_constraints(&constraints) else {
            camera_error.set(Some(
                "Camera could not be started. Upload images instead.".to_string(),
            ));
            return;
        };

        wasm_bindgen_futures::spawn_local(async move {
            match JsFuture::from(promise).await {
                Ok(stream_val) => {
                    if let Ok(stream) = stream_val.dyn_into::<web_sys::MediaStream>() {
                        camera_stream.set(Some(SendWrapperStream(stream.clone())));
                        camera_active.set(true);
                        yield_browser_paint().await;
                        if let Some(video) = video_ref.get_untracked() {
                            video.set_src_object(Some(&stream));
                            let _ = video.play();
                        }
                    }
                }
                Err(_) => {
                    camera_error.set(Some(
                        "Camera access was blocked or unavailable. Allow camera permission, or upload images instead."
                            .to_string(),
                    ));
                }
            }
        });
    };

    let ingest_raw_page_bytes =
        move |raw_bytes: Vec<u8>, label: String, auto_orient: bool, auto_crop: bool| -> Option<ScanPageItem> {
            let (jpeg_bytes, w, h) = if auto_orient {
                let (upright, uw, uh, _, _) = auto_orient_image_bytes(&raw_bytes);
                (upright, uw, uh)
            } else {
                let img = image::load_from_memory(&raw_bytes).ok()?;
                let (iw, ih) = (img.width(), img.height());
                let rgba = img.to_rgba8();
                let jpg = encode_rgba_jpeg(rgba.as_raw(), iw, ih, 90).ok()?;
                (jpg, iw, ih)
            };
            let detected = detect_quad_for_bytes(&jpeg_bytes, 0);
            let initial_quad = if auto_crop { detected } else { None };
            let thumb_url = make_thumbnail_data_url(&jpeg_bytes, 160);
    Some(ScanPageItem {
        id: next_uid("scan"),
        _name: label,
        jpeg_bytes,
                width: w,
                height: h,
                thumb_url,
                rotation: 0,
                quad: initial_quad,
                auto_detected_quad: detected,
                crop_revision: 0,
                filter: ScanFilterId::Superscan,
                adj: ScanAdjustments::default(),
                eraser: Vec::new(),
            })
        };

    let capture_camera_frame = move |_| {
        let Some(video) = video_ref.get() else {
            return;
        };
        let vw = video.video_width();
        let vh = video.video_height();
        if vw == 0 || vh == 0 {
            return;
        }
        let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        let Ok(el) = doc.create_element("canvas") else {
            return;
        };
        let Ok(canvas) = el.dyn_into::<web_sys::HtmlCanvasElement>() else {
            return;
        };
        let cap_scale = (2000.0 / (vw.max(vh) as f64)).min(1.0);
        let cw = ((vw as f64) * cap_scale).round().max(16.0) as u32;
        let ch = ((vh as f64) * cap_scale).round().max(16.0) as u32;
        canvas.set_width(cw);
        canvas.set_height(ch);
        let Some(ctx) = canvas
            .get_context("2d")
            .ok()
            .flatten()
            .and_then(|c| c.dyn_into::<web_sys::CanvasRenderingContext2d>().ok())
        else {
            return;
        };
        let _ = ctx.draw_image_with_html_video_element_and_dw_and_dh(
            &video,
            0.0,
            0.0,
            cw as f64,
            ch as f64,
        );
        let Ok(img_data) = ctx.get_image_data(0.0, 0.0, cw as f64, ch as f64) else {
            return;
        };
        let raw_rgba = img_data.data().to_vec();
        let Ok(jpg) = encode_rgba_jpeg(&raw_rgba, cw, ch, 92) else {
            return;
        };
        let st = settings.get_untracked();
        let auto_orient = st.scan_auto_orient_on_import.unwrap_or(true);
        let auto_crop = st.scan_auto_crop_on_import.unwrap_or(true);
        let next_num = pages.get_untracked().len() + 1;
        if let Some(item) = ingest_raw_page_bytes(jpg, format!("Scan {next_num}"), auto_orient, auto_crop)
        {
            let id = item.id.clone();
            pages.update(|list| list.push(item));
            active_id.set(Some(id));
            toast.success(format!("Page {next_num} captured."));
        }
    };

    let handle_file_list = move |file_list: web_sys::FileList| {
        let len = file_list.length();
        if len == 0 {
            return;
        }
        let mut files = Vec::with_capacity(len as usize);
        for i in 0..len {
            if let Some(f) = file_list.get(i) {
                files.push(f);
            }
        }
        let st = settings.get_untracked();
        let auto_orient = st.scan_auto_orient_on_import.unwrap_or(true);
        let auto_crop = st.scan_auto_crop_on_import.unwrap_or(true);

        if pages.get_untracked().is_empty() {
            if let Some(first) = files.first() {
                let stem = sanitize_export_stem(&first.name());
                if !stem.is_empty() {
                    doc_name.set(stem.replace('_', " "));
                }
            }
        }

        wasm_bindgen_futures::spawn_local(async move {
            let total_files = files.len();
            progress.set(Some(ProgressBubbleState {
                kind_import: true,
                format_label: "Document".to_string(),
                message: format!("Reading {total_files} file{}…", if total_files == 1 { "" } else { "s" }),
                percent: 8,
                done: false,
            }));
            yield_browser_paint().await;

            let mut added_count = 0usize;
            for (fi, file) in files.into_iter().enumerate() {
                let fname = file.name();
                let lower = fname.to_ascii_lowercase();
                let ftype = file.type_().to_ascii_lowercase();
                let is_pdf = lower.ends_with(".pdf") || ftype == "application/pdf";
                let is_zip = lower.ends_with(".zip")
                    || ftype == "application/zip"
                    || ftype == "application/x-zip-compressed";

                let Ok(ab) = JsFuture::from(file.array_buffer()).await else {
                    continue;
                };
                let bytes = js_sys::Uint8Array::new(&ab).to_vec();

                if is_zip {
                    if let Ok(mut entries) = extract_zip_raw_entries(&bytes) {
                        entries.sort_by(|a, b| a.0.cmp(&b.0));
                        let total_z = entries.len().max(1);
                        for (zi, (entry_name, entry_bytes)) in entries.into_iter().enumerate() {
                            let elower = entry_name.to_ascii_lowercase();
                            let short = entry_name
                                .rsplit('/')
                                .next()
                                .unwrap_or(&entry_name)
                                .to_string();
                            let pct = 10 + (((zi + 1) * 85) / total_z) as u8;
                            if elower.ends_with(".pdf") {
                                if let Ok(info) = open_pdf_document(&entry_bytes).await {
                                    let num = info.num_pages.max(1);
                                    for p in 1..=num {
                                        progress.set(Some(ProgressBubbleState {
                                            kind_import: true,
                                            format_label: "ZIP".to_string(),
                                            message: format!("Importing {short} · page {p}/{num}…"),
                                            percent: pct.min(96),
                                            done: false,
                                        }));
                                        yield_browser_paint().await;
                                        if let Ok(jpg) =
                                            render_pdf_page_jpeg_bytes(info.handle, p, 2.0).await
                                        {
                                            if let Some(item) = ingest_raw_page_bytes(
                                                jpg,
                                                format!("{short} · Page {p}"),
                                                auto_orient,
                                                auto_crop,
                                            ) {
                                                let pid = item.id.clone();
                                                pages.update(|list| {
                                                    if list.is_empty() {
                                                        active_id.set(Some(pid));
                                                    }
                                                    list.push(item);
                                                });
                                                added_count += 1;
                                            }
                                        }
                                    }
                                    close_pdf_document(info.handle);
                                }
                            } else if elower.ends_with(".jpg")
                                || elower.ends_with(".jpeg")
                                || elower.ends_with(".png")
                                || elower.ends_with(".webp")
                                || elower.ends_with(".bmp")
                            {
                                progress.set(Some(ProgressBubbleState {
                                    kind_import: true,
                                    format_label: "ZIP".to_string(),
                                    message: format!("Importing {short} ({}/{total_z})…", zi + 1),
                                    percent: pct.min(96),
                                    done: false,
                                }));
                                yield_browser_paint().await;
                                if let Some(item) = ingest_raw_page_bytes(
                                    entry_bytes,
                                    short,
                                    auto_orient,
                                    auto_crop,
                                ) {
                                    let pid = item.id.clone();
                                    pages.update(|list| {
                                        if list.is_empty() {
                                            active_id.set(Some(pid));
                                        }
                                        list.push(item);
                                    });
                                    added_count += 1;
                                }
                            }
                        }
                    }
                } else if is_pdf {
                    if let Ok(info) = open_pdf_document(&bytes).await {
                        let num = info.num_pages.max(1);
                        for p in 1..=num {
                            let pct = 10 + (((p as usize) * 84) / (num as usize).max(1)) as u8;
                            progress.set(Some(ProgressBubbleState {
                                kind_import: true,
                                format_label: "PDF".to_string(),
                                message: format!("Importing PDF page {p} of {num}…"),
                                percent: pct.min(96),
                                done: false,
                            }));
                            yield_browser_paint().await;
                            if let Ok(jpg) = render_pdf_page_jpeg_bytes(info.handle, p, 2.0).await {
                                if let Some(item) = ingest_raw_page_bytes(
                                    jpg,
                                    format!("{fname} · Page {p}"),
                                    auto_orient,
                                    auto_crop,
                                ) {
                                    let pid = item.id.clone();
                                    pages.update(|list| {
                                        if list.is_empty() {
                                            active_id.set(Some(pid));
                                        }
                                        list.push(item);
                                    });
                                    added_count += 1;
                                }
                            }
                        }
                        close_pdf_document(info.handle);
                    }
                } else {
                    let pct = 12 + (((fi + 1) * 82) / total_files.max(1)) as u8;
                    progress.set(Some(ProgressBubbleState {
                        kind_import: true,
                        format_label: "Image".to_string(),
                        message: format!("Analyzing image {} of {total_files}…", fi + 1),
                        percent: pct.min(96),
                        done: false,
                    }));
                    yield_browser_paint().await;
                    if let Some(item) =
                        ingest_raw_page_bytes(bytes, fname, auto_orient, auto_crop)
                    {
                        let pid = item.id.clone();
                        pages.update(|list| {
                            if list.is_empty() {
                                active_id.set(Some(pid));
                            }
                            list.push(item);
                        });
                        added_count += 1;
                    }
                }
            }

            camera_active.set(false);
            progress.set(Some(ProgressBubbleState {
                kind_import: true,
                format_label: "Document".to_string(),
                message: format!(
                    "Imported {added_count} page{}.",
                    if added_count == 1 { "" } else { "s" }
                ),
                percent: 100,
                done: true,
            }));
            if added_count > 0 {
                toast.success(format!(
                    "Added {added_count} scanned page{}.",
                    if added_count == 1 { "" } else { "s" }
                ));
            } else {
                toast.error("Could not decode the selected file(s).");
            }
            if let Some(win) = web_sys::window() {
                let cb = wasm_bindgen::closure::Closure::once_into_js(move || {
                    progress.set(None);
                });
                let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                    cb.unchecked_ref(),
                    1400,
                );
            }
        });
    };

    // Re-render preview canvas & filter thumbnails whenever active page or mode changes
    Effect::new(move |_| {
        let Some(page) = active_page.get() else {
            cached_live_rgba.set(None);
            return;
        };
        if camera_active.get() || arranging.get() {
            return;
        }
        let show_raw = crop_mode.get();
        let _ = erase_mode.get();

        if !show_raw {
            filter_thumbs.set(render_filter_thumbnails(&page));
        }

        if let Ok((rgba, pre_erase, w, h)) = render_scan_page_rgba(&page, show_raw, 1080) {
            if let Some(canvas) = preview_canvas_ref.get() {
                paint_rgba_to_canvas(&canvas, &rgba, w, h);
            }
            cached_live_rgba.set(Some((rgba, pre_erase, w, h)));
        }
    });

    // Apply zoom transform on canvas frame in Clean-up mode
    Effect::new(move |_| {
        let z = if erase_mode.get() { zoom_pct.get() } else { 1.0 };
        if let Some(canvas) = preview_canvas_ref.get() {
            if let Some(frame) = canvas
                .parent_element()
                .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
            {
                let style = frame.style();
                if (z - 1.0).abs() < 0.01 {
                    let _ = style.remove_property("transform");
                } else {
                    let _ = style.set_property("transform", &format!("scale({z:.3})"));
                    let _ = style.set_property("transform-origin", "center center");
                }
            }
        }
    });

    let rotate_active = move |cw_steps: i32| {
        let Some(cur) = active_page.get_untracked() else {
            return;
        };
        let delta_deg = match cw_steps.rem_euclid(4) {
            1 => 90u16,
            2 => 180u16,
            3 => 270u16,
            _ => 0u16,
        };
        let next_rot = (cur.rotation + delta_deg) % 360;
        let next_quad = cur.quad.map(|q| rotate_quad(&q, cw_steps));
        let next_auto = cur.auto_detected_quad.map(|q| rotate_quad(&q, cw_steps));
        let next_strokes = rotate_erase_strokes(&cur.eraser, cw_steps);
        if crop_mode.get_untracked() {
            crop_draft.update(|q| *q = rotate_quad(q, cw_steps));
            snapped_corner.set(None);
            if let Ok((rgba, w, h)) = decode_rotated_rgba(&cur.jpeg_bytes, next_rot, 720) {
                local_edge_field.set(Some(prepare_local_edges(&rgba, w as usize, h as usize)));
            }
        }
        erase_redo_stacks.update(|map| {
            if let Some(stack) = map.get_mut(&cur.id) {
                *stack = rotate_erase_strokes(stack, cw_steps);
            }
        });
        pages.update(|list| {
            if let Some(item) = list.iter_mut().find(|p| p.id == cur.id) {
                item.rotation = next_rot;
                item.quad = next_quad;
                item.auto_detected_quad = next_auto;
                item.eraser = next_strokes;
            }
        });
    };

    let auto_orient_active = move |_| {
        let Some(cur) = active_page.get_untracked() else {
            return;
        };
        busy.set(Some("Detecting orientation…".to_string()));
        if let Ok((rgba, w, h)) = decode_rotated_rgba(&cur.jpeg_bytes, cur.rotation, 1200) {
            if let Ok(rot_jpg) = encode_rgba_jpeg(&rgba, w, h, 88) {
                let (_, _, _, angle, reason) = auto_orient_image_bytes(&rot_jpg);
                match angle {
                    90 => {
                        rotate_active(1);
                        toast.success(format!("Rotated 90° upright · {reason}"));
                    }
                    180 => {
                        rotate_active(2);
                        toast.success(format!("Rotated 180° upright · {reason}"));
                    }
                    270 => {
                        rotate_active(-1);
                        toast.success(format!("Rotated 270° upright · {reason}"));
                    }
                    _ => {
                        toast.success("Page is already in 0° upright orientation.");
                    }
                }
            }
        }
        busy.set(None);
    };

    let auto_orient_all = move |_| {
        let snapshot = pages.get_untracked();
        if snapshot.is_empty() {
            return;
        }
        busy.set(Some(format!("Analyzing {} pages…", snapshot.len())));
        let mut rotated_count = 0usize;
        for p in &snapshot {
            if let Ok((rgba, w, h)) = decode_rotated_rgba(&p.jpeg_bytes, p.rotation, 1100) {
                if let Ok(rot_jpg) = encode_rgba_jpeg(&rgba, w, h, 86) {
                    let (_, _, _, angle, _) = auto_orient_image_bytes(&rot_jpg);
                    let steps = match angle {
                        90 => 1,
                        180 => 2,
                        270 => -1,
                        _ => 0,
                    };
                    if steps != 0 {
                        rotated_count += 1;
                        let next_rot = (p.rotation + angle) % 360;
                        let next_quad = p.quad.map(|q| rotate_quad(&q, steps));
                        let next_auto = p.auto_detected_quad.map(|q| rotate_quad(&q, steps));
                        let next_eraser = rotate_erase_strokes(&p.eraser, steps);
                        let pid = p.id.clone();
                        pages.update(|list| {
                            if let Some(item) = list.iter_mut().find(|x| x.id == pid) {
                                item.rotation = next_rot;
                                item.quad = next_quad;
                                item.auto_detected_quad = next_auto;
                                item.eraser = next_eraser;
                            }
                        });
                    }
                }
            }
        }
        busy.set(None);
        if rotated_count > 0 {
            toast.success(format!(
                "Auto-oriented {rotated_count} page{}.",
                if rotated_count == 1 { "" } else { "s" }
            ));
        } else {
            toast.success("All pages are already in upright orientation.");
        }
    };

    let auto_crop_all = move || {
        let snapshot = pages.get_untracked();
        if snapshot.is_empty() || busy.get_untracked().is_some() {
            return;
        }
        wasm_bindgen_futures::spawn_local(async move {
            let total = snapshot.len();
            busy.set(Some(format!("Auto-cropping {total} page(s)…")));
            let mut cropped = 0usize;
            for (idx, p) in snapshot.iter().enumerate() {
                let pct = 8 + (((idx + 1) * 88) / total.max(1)) as u8;
                progress.set(Some(ProgressBubbleState {
                    kind_import: true,
                    format_label: "Auto-crop".to_string(),
                    message: format!("Detecting edges on page {} of {total}…", idx + 1),
                    percent: pct.min(98),
                    done: false,
                }));
                yield_browser_paint().await;
                if let Some(q) = detect_quad_for_bytes(&p.jpeg_bytes, p.rotation) {
                    let applied = if same_quad(&q, &FULL_IMAGE_QUAD) {
                        None
                    } else {
                        cropped += 1;
                        Some(q)
                    };
                    let pid = p.id.clone();
                    pages.update(|list| {
                        if let Some(item) = list.iter_mut().find(|x| x.id == pid) {
                            item.quad = applied;
                            item.auto_detected_quad = Some(q);
                            item.crop_revision = item.crop_revision.saturating_add(1);
                        }
                    });
                }
            }
            busy.set(None);
            progress.set(Some(ProgressBubbleState {
                kind_import: true,
                format_label: "Auto-crop".to_string(),
                message: format!("Auto-cropped {cropped} of {total} page(s)."),
                percent: 100,
                done: true,
            }));
            toast.success(format!(
                "Auto-detected edges on {cropped} of {total} page{}.",
                if total == 1 { "" } else { "s" }
            ));
            if let Some(win) = web_sys::window() {
                let cb = Closure::once_into_js(move || {
                    progress.set(None);
                });
                let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                    cb.unchecked_ref(),
                    1300,
                );
            }
        });
    };

    // Wire SettingsModal custom events + Escape dismissal + beforeunload guard
    if let Some(win) = web_sys::window() {
        let on_orient_active = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
            auto_orient_active(web_sys::MouseEvent::new("click").unwrap());
        });
        let on_orient_all = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
            auto_orient_all(web_sys::MouseEvent::new("click").unwrap());
        });
        let on_crop_all = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
            auto_crop_all();
        });
        let on_keydown = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(
            move |ev: web_sys::KeyboardEvent| {
                if ev.key() == "Escape" {
                    if export_menu_open.get_untracked() {
                        export_menu_open.set(false);
                    } else if sheet_open.get_untracked() {
                        sheet_open.set(false);
                    } else if feather_popover_open.get_untracked() {
                        feather_popover_open.set(false);
                    } else if erase_mode.get_untracked() {
                        stroke_draft.set(None);
                        zoom_pct.set(1.0);
                        erase_mode.set(false);
                    } else if crop_mode.get_untracked() {
                        crop_drag.set(None);
                        active_handle.set(None);
                        snapped_corner.set(None);
                        crop_mode.set(false);
                    }
                }
            },
        );
        let on_beforeunload =
            Closure::<dyn FnMut(web_sys::Event)>::new(move |ev: web_sys::Event| {
                if !pages.get_untracked().is_empty() {
                    ev.prevent_default();
                    let _ = js_sys::Reflect::set(
                        &ev,
                        &wasm_bindgen::JsValue::from_str("returnValue"),
                        &wasm_bindgen::JsValue::from_str(""),
                    );
                }
            });

        let _ = win.add_event_listener_with_callback(
            "camscanner-auto-orient-active",
            on_orient_active.as_ref().unchecked_ref(),
        );
        let _ = win.add_event_listener_with_callback(
            "camscanner-auto-orient-all",
            on_orient_all.as_ref().unchecked_ref(),
        );
        let _ = win.add_event_listener_with_callback(
            "camscanner-auto-crop-all",
            on_crop_all.as_ref().unchecked_ref(),
        );
        let _ = win.add_event_listener_with_callback(
            "keydown",
            on_keydown.as_ref().unchecked_ref(),
        );
        let _ = win.add_event_listener_with_callback(
            "beforeunload",
            on_beforeunload.as_ref().unchecked_ref(),
        );

        let listeners = StoredValue::new_local(Some((
            win.clone(),
            on_orient_active,
            on_orient_all,
            on_crop_all,
            on_keydown,
            on_beforeunload,
        )));
        on_cleanup(move || {
            listeners.update_value(|slot| {
                if let Some((
                    w,
                    cb_orient_active,
                    cb_orient_all,
                    cb_crop_all,
                    cb_keydown,
                    cb_beforeunload,
                )) = slot.take()
                {
                    let _ = w.remove_event_listener_with_callback(
                        "camscanner-auto-orient-active",
                        cb_orient_active.as_ref().unchecked_ref(),
                    );
                    let _ = w.remove_event_listener_with_callback(
                        "camscanner-auto-orient-all",
                        cb_orient_all.as_ref().unchecked_ref(),
                    );
                    let _ = w.remove_event_listener_with_callback(
                        "camscanner-auto-crop-all",
                        cb_crop_all.as_ref().unchecked_ref(),
                    );
                    let _ = w.remove_event_listener_with_callback(
                        "keydown",
                        cb_keydown.as_ref().unchecked_ref(),
                    );
                    let _ = w.remove_event_listener_with_callback(
                        "beforeunload",
                        cb_beforeunload.as_ref().unchecked_ref(),
                    );
                }
            });
        });
    }

    let move_page_to = move |from: usize, to: usize| {
        pages.update(|list| {
            if from < list.len() && to < list.len() && from != to {
                let item = list.remove(from);
                list.insert(to, item);
            }
        });
    };

    let delete_page = move |page_id: String| {
        let mut next_active = None;
        pages.update(|list| {
            if let Some(pos) = list.iter().position(|p| p.id == page_id) {
                list.remove(pos);
                if !list.is_empty() {
                    let idx = pos.min(list.len() - 1);
                    next_active = Some(list[idx].id.clone());
                }
            }
        });
        if active_id.get_untracked().as_deref() == Some(page_id.as_str()) {
            active_id.set(next_active);
        }
    };

    /* ------------------------------------------------------------------
       Crop Mode Handlers
       ------------------------------------------------------------------ */

    let enter_crop_mode = move |_| {
        let Some(cur) = active_page.get_untracked() else {
            return;
        };
        sheet_open.set(false);
        erase_mode.set(false);
        zoom_pct.set(1.0);
        let initial = cur
            .quad
            .or(cur.auto_detected_quad)
            .unwrap_or(FULL_IMAGE_QUAD);
        crop_draft.set(initial);
        crop_manual.set(false);
        snapped_corner.set(None);
        active_handle.set(None);
        if let Ok((rgba, w, h)) = decode_rotated_rgba(&cur.jpeg_bytes, cur.rotation, 720) {
            local_edge_field.set(Some(prepare_local_edges(&rgba, w as usize, h as usize)));
        } else {
            local_edge_field.set(None);
        }
        crop_mode.set(true);
    };

    let save_crop_draft = move || -> bool {
        let Some(cur) = active_page.get_untracked() else {
            return false;
        };
        let draft = crop_draft.get_untracked();
        if !is_sane_quad(&draft) {
            toast.error("This selection looks invalid — adjust the crop corners first.");
            return false;
        }
        let next_q = if same_quad(&draft, &FULL_IMAGE_QUAD) {
            None
        } else {
            Some(draft)
        };
        pages.update(|list| {
            if let Some(item) = list.iter_mut().find(|p| p.id == cur.id) {
                item.quad = next_q;
                item.crop_revision = item.crop_revision.saturating_add(1);
            }
        });
        true
    };

    let cancel_crop = move || {
        crop_drag.set(None);
        active_handle.set(None);
        snapped_corner.set(None);
        crop_mode.set(false);
    };

    let apply_crop = move |_| {
        if save_crop_draft() {
            cancel_crop();
            toast.success("Crop applied.");
        }
    };

    let shift_crop_page = move |dir: isize| {
        let list = pages.get_untracked();
        if list.len() < 2 || !save_crop_draft() {
            return;
        }
        let idx = active_page_index.get_untracked() as isize;
        let next_idx = (idx + dir).rem_euclid(list.len() as isize) as usize;
        let next = &list[next_idx];
        active_id.set(Some(next.id.clone()));
        crop_draft.set(
            next.quad
                .or(next.auto_detected_quad)
                .unwrap_or(FULL_IMAGE_QUAD),
        );
        crop_manual.set(false);
        snapped_corner.set(None);
    };

    let detect_crop_now = move |_| {
        let Some(cur) = active_page.get_untracked() else {
            return;
        };
        if let Some(q) = detect_quad_for_bytes(&cur.jpeg_bytes, cur.rotation) {
            crop_draft.set(q);
            crop_manual.set(false);
            pages.update(|list| {
                if let Some(item) = list.iter_mut().find(|p| p.id == cur.id) {
                    item.auto_detected_quad = Some(q);
                }
            });
            toast.success("Page edges detected — adjust corners if needed.");
        } else {
            toast.info("Could not find distinct page borders; drag the corners manually.");
        }
    };

    let on_crop_pointer_down = move |ev: web_sys::PointerEvent| {
        if !crop_mode.get_untracked() {
            return;
        }
        let Some(layer) = crop_layer_ref.get_untracked() else {
            return;
        };
        let rect = layer.get_bounding_client_rect();
        let rw = rect.width() as f32;
        let rh = rect.height() as f32;
        if rw <= 1.0 || rh <= 1.0 {
            return;
        }
        let px = (ev.client_x() as f32) - (rect.left() as f32);
        let py = (ev.client_y() as f32) - (rect.top() as f32);
        let draft = crop_draft.get_untracked();

        // Hit-test corners first (36px touch radius)
        let mut best_corner = None;
        let mut best_dist = 36.0f32;
        for c in [QuadCorner::Tl, QuadCorner::Tr, QuadCorner::Br, QuadCorner::Bl] {
            let pt = corner_get(&draft, c);
            let d = (pt.x * rw - px).hypot(pt.y * rh - py);
            if d < best_dist {
                best_dist = d;
                best_corner = Some(c);
            }
        }
        if let Some(corner) = best_corner {
            ev.prevent_default();
            if let Some(el) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            {
                let _ = el.set_pointer_capture(ev.pointer_id());
            }
            crop_manual.set(true);
            active_handle.set(Some(ActiveCropHandle::Corner(corner)));
            crop_drag.set(Some(CropDragState::Corner(corner)));
            return;
        }

        // Hit-test mid-edge handles (24px touch band)
        let mut best_edge = None;
        let mut best_edge_dist = 24.0f32;
        for edge in [
            QuadEdge::Top,
            QuadEdge::Right,
            QuadEdge::Bottom,
            QuadEdge::Left,
        ] {
            let (ca, cb) = edge_corners(edge);
            let a = corner_get(&draft, ca);
            let b = corner_get(&draft, cb);
            let ax = a.x * rw;
            let ay = a.y * rh;
            let vx = b.x * rw - ax;
            let vy = b.y * rh - ay;
            let len2 = (vx * vx + vy * vy).max(1.0);
            let t = (((px - ax) * vx + (py - ay) * vy) / len2).clamp(0.12, 0.88);
            let d = (px - (ax + vx * t)).hypot(py - (ay + vy * t));
            if d < best_edge_dist {
                best_edge_dist = d;
                best_edge = Some(edge);
            }
        }

        if let Some(edge) = best_edge {
            ev.prevent_default();
            if let Some(el) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            {
                let _ = el.set_pointer_capture(ev.pointer_id());
            }
            let (ca, cb) = edge_corners(edge);
            let a = corner_get(&draft, ca);
            let b = corner_get(&draft, cb);
            let vx = (b.x - a.x) * rw;
            let vy = (b.y - a.y) * rh;
            let len = vx.hypot(vy).max(1.0);
            crop_manual.set(true);
            active_handle.set(Some(ActiveCropHandle::Edge(edge)));
            crop_drag.set(Some(CropDragState::Edge {
                edge,
                normal_x: -vy / len,
                normal_y: vx / len,
                start_x: ev.client_x() as f32,
                start_y: ev.client_y() as f32,
                rect_w: rw,
                rect_h: rh,
                a_start: a,
                b_start: b,
            }));
        }
    };

    let on_crop_pointer_move = move |ev: web_sys::PointerEvent| {
        let Some(drag) = crop_drag.get_untracked() else {
            return;
        };
        let Some(layer) = crop_layer_ref.get_untracked() else {
            return;
        };
        let rect = layer.get_bounding_client_rect();
        let rw = (rect.width() as f32).max(1.0);
        let rh = (rect.height() as f32).max(1.0);

        match drag {
            CropDragState::Corner(corner) => {
                let mut nx = (((ev.client_x() as f32) - (rect.left() as f32)) / rw).clamp(0.0, 1.0);
                let mut ny = (((ev.client_y() as f32) - (rect.top() as f32)) / rh).clamp(0.0, 1.0);
                let mut snapped = None;

                if edge_snapping.get_untracked() {
                    if let Some(auto_q) =
                        active_page.get_untracked().and_then(|p| p.auto_detected_quad)
                    {
                        let target = corner_get(&auto_q, corner);
                        let d_px = ((nx - target.x) * rw).hypot((ny - target.y) * rh);
                        if d_px <= 18.0 {
                            nx = target.x;
                            ny = target.y;
                            snapped = Some(corner);
                        }
                    }
                    if snapped.is_none() {
                        if let Some(field) = local_edge_field.get_untracked() {
                            if let Some(ridge_pt) =
                                field.snap_point_to_ridge(Pt2 { x: nx, y: ny }, rw, rh, 22.0)
                            {
                                nx = ridge_pt.x;
                                ny = ridge_pt.y;
                                snapped = Some(corner);
                            }
                        }
                    }
                }
                snapped_corner.set(snapped);
                crop_draft.update(|q| corner_set(q, corner, Pt2 { x: nx, y: ny }));
            }
            CropDragState::Edge {
                edge,
                normal_x,
                normal_y,
                start_x,
                start_y,
                rect_w,
                rect_h,
                a_start,
                b_start,
            } => {
                let dx_px = (ev.client_x() as f32) - start_x;
                let dy_px = (ev.client_y() as f32) - start_y;
                let proj = dx_px * normal_x + dy_px * normal_y;
                let dx = (normal_x * proj) / rect_w.max(1.0);
                let dy = (normal_y * proj) / rect_h.max(1.0);
                let (ca, cb) = edge_corners(edge);
                let mut na = Pt2 {
                    x: (a_start.x + dx).clamp(0.0, 1.0),
                    y: (a_start.y + dy).clamp(0.0, 1.0),
                };
                let mut nb = Pt2 {
                    x: (b_start.x + dx).clamp(0.0, 1.0),
                    y: (b_start.y + dy).clamp(0.0, 1.0),
                };
                let mut snapped = None;
                if edge_snapping.get_untracked() {
                    if let Some(field) = local_edge_field.get_untracked() {
                        if let Some((sa, sb)) =
                            field.snap_edge_to_ridge(na, nb, rect_w, rect_h, 22.0)
                        {
                            na = sa;
                            nb = sb;
                            snapped = Some(ca);
                        }
                    }
                }
                snapped_corner.set(snapped);
                crop_draft.update(|q| {
                    corner_set(q, ca, na);
                    corner_set(q, cb, nb);
                });
            }
        }
    };

    let on_crop_pointer_up = move |_: web_sys::PointerEvent| {
        crop_drag.set(None);
        active_handle.set(None);
        snapped_corner.set(None);
    };

    let nudge_crop_corner = move |ev: web_sys::KeyboardEvent, corner: QuadCorner| {
        if ev.is_composing() || ev.key_code() == 229 {
            return;
        }
        let key = ev.key();
        if !matches!(
            key.as_str(),
            "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown"
        ) {
            return;
        }
        ev.prevent_default();
        let Some(cur) = active_page.get_untracked() else {
            return;
        };
        let turned = cur.rotation == 90 || cur.rotation == 270;
        let w = (if turned { cur.height } else { cur.width }).max(100) as f32;
        let h = (if turned { cur.width } else { cur.height }).max(100) as f32;
        let step = if ev.shift_key() { 10.0 } else { 1.0 };
        let mut next = crop_draft.get_untracked();
        let pt = corner_get(&next, corner);
        let dx = match key.as_str() {
            "ArrowRight" => step / w,
            "ArrowLeft" => -step / w,
            _ => 0.0,
        };
        let dy = match key.as_str() {
            "ArrowDown" => step / h,
            "ArrowUp" => -step / h,
            _ => 0.0,
        };
        corner_set(
            &mut next,
            corner,
            Pt2 {
                x: (pt.x + dx).clamp(0.0, 1.0),
                y: (pt.y + dy).clamp(0.0, 1.0),
            },
        );
        if is_sane_quad(&next) {
            crop_manual.set(true);
            crop_draft.set(next);
        }
    };

    /* ------------------------------------------------------------------
       Clean-Up / Stain Eraser Handlers
       ------------------------------------------------------------------ */

    let enter_erase_mode = move |_| {
        if active_page.get_untracked().is_none() {
            return;
        }
        sheet_open.set(false);
        crop_mode.set(false);
        zoom_pct.set(1.0);
        erase_mode.set(true);
    };

    let exit_erase_mode = move |_| {
        stroke_draft.set(None);
        feather_popover_open.set(false);
        zoom_pct.set(1.0);
        erase_mode.set(false);
    };

    let brush_norm_radius = move || -> f32 {
        let Some(layer) = erase_layer_ref.get_untracked() else {
            return 0.025;
        };
        let rect = layer.get_bounding_client_rect();
        let min_side = rect.width().min(rect.height()).max(80.0) as f32;
        ((brush_px.get_untracked() as f32) * 0.5 / min_side).clamp(0.004, 0.18)
    };

    let brush_feather_px = move || -> f32 {
        // hardness 1.0 => crisp 0.5px feather; hardness 0.0 => soft 8.0px feather
        let h = brush_hardness.get_untracked().clamp(0.0, 1.0);
        0.5 + (1.0 - h) * 7.5
    };

    let on_erase_pointer_down = move |ev: web_sys::PointerEvent| {
        if !erase_mode.get_untracked() {
            return;
        }
        let Some(layer) = erase_layer_ref.get_untracked() else {
            return;
        };
        ev.prevent_default();
        if let Some(el) = ev
            .current_target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        {
            let _ = el.set_pointer_capture(ev.pointer_id());
        }
        let rect = layer.get_bounding_client_rect();
        let rw = (rect.width() as f32).max(1.0);
        let rh = (rect.height() as f32).max(1.0);
        let nx = (((ev.client_x() as f32) - (rect.left() as f32)) / rw).clamp(0.0, 1.0);
        let ny = (((ev.client_y() as f32) - (rect.top() as f32)) / rh).clamp(0.0, 1.0);
        let r_norm = brush_norm_radius();
        let feather = Some(brush_feather_px());
        let mode = Some(cleanup_brush.get_untracked());

        let dab_pt = ErasePoint {
            x: nx,
            y: ny,
            r: r_norm,
            feather,
        };
        let single_dab = ScanEraseStroke {
            pts: vec![dab_pt],
            mode,
            feather,
        };
        stroke_draft.set(Some(single_dab.clone()));

        cached_live_rgba.update(|slot| {
            if let Some((rgba, pre_erase, w, h)) = slot {
                apply_erase_strokes_rgba(
                    rgba,
                    Some(pre_erase),
                    *w as usize,
                    *h as usize,
                    &[single_dab],
                );
                if let Some(canvas) = preview_canvas_ref.get_untracked() {
                    paint_rgba_to_canvas(&canvas, rgba, *w, *h);
                }
            }
        });
    };

    let on_erase_pointer_move = move |ev: web_sys::PointerEvent| {
        let Some(layer) = erase_layer_ref.get_untracked() else {
            return;
        };
        let rect = layer.get_bounding_client_rect();
        let rw = (rect.width() as f32).max(1.0);
        let rh = (rect.height() as f32).max(1.0);
        let lx = (ev.client_x() as f32) - (rect.left() as f32);
        let ly = (ev.client_y() as f32) - (rect.top() as f32);
        let bpx = brush_px.get_untracked();
        ring_style.set(format!(
            "opacity: 1; width: {bpx}px; height: {bpx}px; left: {lx:.1}px; top: {ly:.1}px; transform: translate(-50%, -50%);"
        ));

        let Some(mut draft) = stroke_draft.get_untracked() else {
            return;
        };
        let nx = (lx / rw).clamp(0.0, 1.0);
        let ny = (ly / rh).clamp(0.0, 1.0);
        let r_norm = brush_norm_radius();
        if let Some(last) = draft.pts.last() {
            if (nx - last.x).hypot(ny - last.y) < r_norm * 0.35 {
                return;
            }
        }
        let feather = draft.feather;
        let pt = ErasePoint {
            x: nx,
            y: ny,
            r: r_norm,
            feather,
        };
        draft.pts.push(pt);
        let dab = ScanEraseStroke {
            pts: vec![pt],
            mode: draft.mode,
            feather,
        };
        stroke_draft.set(Some(draft));

        cached_live_rgba.update(|slot| {
            if let Some((rgba, pre_erase, w, h)) = slot {
                apply_erase_strokes_rgba(rgba, Some(pre_erase), *w as usize, *h as usize, &[dab]);
                if let Some(canvas) = preview_canvas_ref.get_untracked() {
                    paint_rgba_to_canvas(&canvas, rgba, *w, *h);
                }
            }
        });
    };

    let on_erase_pointer_up = move |_: web_sys::PointerEvent| {
        let Some(completed) = stroke_draft.get_untracked() else {
            return;
        };
        stroke_draft.set(None);
        if completed.pts.is_empty() {
            return;
        }
        if let Some(cur) = active_page.get_untracked() {
            erase_redo_stacks.update(|map| {
                map.remove(&cur.id);
            });
            pages.update(|list| {
                if let Some(item) = list.iter_mut().find(|p| p.id == cur.id) {
                    item.eraser.push(completed);
                }
            });
        }
    };

    let undo_erase = move |_| {
        let Some(cur) = active_page.get_untracked() else {
            return;
        };
        let mut popped = None;
        pages.update(|list| {
            if let Some(item) = list.iter_mut().find(|p| p.id == cur.id) {
                popped = item.eraser.pop();
            }
        });
        if let Some(st) = popped {
            erase_redo_stacks.update(|map| {
                map.entry(cur.id).or_default().push(st);
            });
        }
    };

    let redo_erase = move |_| {
        let Some(cur) = active_page.get_untracked() else {
            return;
        };
        let mut restored = None;
        erase_redo_stacks.update(|map| {
            if let Some(stack) = map.get_mut(&cur.id) {
                restored = stack.pop();
            }
        });
        if let Some(st) = restored {
            pages.update(|list| {
                if let Some(item) = list.iter_mut().find(|p| p.id == cur.id) {
                    item.eraser.push(st);
                }
            });
        }
    };

    let clear_erase = move |_| {
        let Some(cur) = active_page.get_untracked() else {
            return;
        };
        erase_redo_stacks.update(|map| {
            map.remove(&cur.id);
        });
        pages.update(|list| {
            if let Some(item) = list.iter_mut().find(|p| p.id == cur.id) {
                item.eraser.clear();
            }
        });
    };

    /* ------------------------------------------------------------------
       Pure-Rust Export (PDF / JPG / PNG / ZIP)
       ------------------------------------------------------------------ */

    let run_export = move |fmt: ScanExportFormat| {
        let snapshot = pages.get_untracked();
        if snapshot.is_empty() || busy.get_untracked().is_some() {
            return;
        }
        export_format.set(fmt);
        let st = settings.get_untracked();
        let base_q = base_jpeg_quality(&st);
        let comp = compression.get_untracked();
        let jpeg_q = comp.map(|c| c.quality).unwrap_or(base_q);
        let page_size = st.scan_page_size.unwrap_or(ScanPageSize::Fit);
        let margin_pt = margin_points(st.scan_margin.unwrap_or(ScanMargin::None));
        let stem = {
            let s = sanitize_export_stem(&doc_name.get_untracked());
            if s.is_empty() {
                "scanned_document".to_string()
            } else {
                s
            }
        };
        let current_uid = auth.user.get_untracked().map(|u| u.uid);

        wasm_bindgen_futures::spawn_local(async move {
            let started = now_ms();
            let n = snapshot.len();
            let label = fmt.upper_label().to_string();
            busy.set(Some("Rendering pages…".to_string()));
            progress.set(Some(ProgressBubbleState {
                kind_import: false,
                format_label: label.clone(),
                message: format!("Preparing {label} export…"),
                percent: 4,
                done: false,
            }));
            yield_browser_paint().await;

            let mut rendered_rgba: Vec<(Vec<u8>, u32, u32)> = Vec::with_capacity(n);
            for (i, p) in snapshot.iter().enumerate() {
                let pct = 5 + (((i + 1) * 60) / n.max(1)) as u8;
                busy.set(Some(format!("Processing page {} of {n}…", i + 1)));
                progress.set(Some(ProgressBubbleState {
                    kind_import: false,
                    format_label: label.clone(),
                    message: format!("Rendering page {} of {n}…", i + 1),
                    percent: pct,
                    done: false,
                }));
                yield_browser_paint().await;

                match render_scan_page_rgba(p, false, 0) {
                    Ok((rgba, _, w, h)) => {
                        let (out_rgba, ow, oh) = if let Some(c) = comp {
                            let sc = effective_scale(&c, w.max(h));
                            if sc < 0.995 {
                                if let Some(img) = RgbaImage::from_raw(w, h, rgba.clone()) {
                                    let nw = ((w as f32) * sc).round().max(8.0) as u32;
                                    let nh = ((h as f32) * sc).round().max(8.0) as u32;
                                    let r = DynamicImage::ImageRgba8(img)
                                        .resize_exact(nw, nh, FilterType::Triangle)
                                        .to_rgba8();
                                    let (rw, rh) = r.dimensions();
                                    (r.into_raw(), rw, rh)
                                } else {
                                    (rgba, w, h)
                                }
                            } else {
                                (rgba, w, h)
                            }
                        } else {
                            (rgba, w, h)
                        };
                        rendered_rgba.push((out_rgba, ow, oh));
                    }
                    Err(e) => {
                        toast.error(format!("Page {} render failed: {e}", i + 1));
                        busy.set(None);
                        progress.set(None);
                        return;
                    }
                }
            }

            progress.set(Some(ProgressBubbleState {
                kind_import: false,
                format_label: label.clone(),
                message: format!("Packaging {label} output…"),
                percent: 82,
                done: false,
            }));
            yield_browser_paint().await;

            let export_result: Result<(Vec<u8>, &'static str, String), String> =
                (|| -> Result<(Vec<u8>, &'static str, String), String> {
                    match fmt {
                        ScanExportFormat::Pdf => {
                            let median_of = |mut vals: Vec<f32>| -> f32 {
                                if vals.is_empty() {
                                    return 595.28;
                                }
                                vals.sort_by(|a, b| {
                                    a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
                                });
                                let mid = vals.len() / 2;
                                if vals.len() % 2 == 1 {
                                    vals[mid]
                                } else {
                                    (vals[mid - 1] + vals[mid]) * 0.5
                                }
                            };
                            let land_med = median_of(
                                rendered_rgba
                                    .iter()
                                    .filter(|(_, w, h)| w > h)
                                    .map(|(_, w, _)| (*w as f32) * 0.75)
                                    .collect(),
                            );
                            let port_med = median_of(
                                rendered_rgba
                                    .iter()
                                    .filter(|(_, w, h)| w <= h)
                                    .map(|(_, w, _)| (*w as f32) * 0.75)
                                    .collect(),
                            );

                            let mut pdf_pages = Vec::with_capacity(rendered_rgba.len());
                            for (rgba, w, h) in rendered_rgba {
                                let img_w_pt = ((w as f32) * 0.75).max(20.0);
                                let img_h_pt = ((h as f32) * 0.75).max(20.0);
                                let (page_w, page_h) = match page_size {
                                    ScanPageSize::Fit => {
                                        let target_w = if w > h { land_med } else { port_med };
                                        let scale =
                                            if img_w_pt > 0.0 { target_w / img_w_pt } else { 1.0 };
                                        (
                                            img_w_pt * scale + margin_pt * 2.0,
                                            img_h_pt * scale + margin_pt * 2.0,
                                        )
                                    }
                                    ScanPageSize::A4 | ScanPageSize::Letter => {
                                        let (bw, bh) = if page_size == ScanPageSize::A4 {
                                            (595.28f32, 841.89f32)
                                        } else {
                                            (612.0f32, 792.0f32)
                                        };
                                        if img_w_pt > img_h_pt {
                                            (bh, bw)
                                        } else {
                                            (bw, bh)
                                        }
                                    }
                                };
                                let pdf_page =
                                    PdfImagePage::from_rgba(&rgba, w, h, page_w, page_h, jpeg_q)?;
                                pdf_pages.push(pdf_page);
                            }
                            let pdf_bytes = build_pdf_from_pages(&pdf_pages, &[]);
                            Ok((pdf_bytes, "application/pdf", format!("{stem}.pdf")))
                        }
                        ScanExportFormat::Docx => {
                            let total_len = rendered_rgba.len();
                            let mut blocks = Vec::with_capacity(total_len);
                            for (idx, (rgba, w, h)) in rendered_rgba.iter().enumerate() {
                                let jpg = encode_rgba_jpeg(rgba, *w, *h, jpeg_q)?;
                                blocks.push(DocxImageBlock {
                                    heading: Some(format!("Page {}", idx + 1)),
                                    caption: None,
                                    jpeg_bytes: jpg,
                                    width_px: *w,
                                    height_px: *h,
                                    page_break_after: idx + 1 < total_len,
                                });
                            }
                            let docx_bytes =
                                build_docx_with_images_bytes(&doc_name.get_untracked(), &blocks);
                            Ok((
                                docx_bytes,
                                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                                format!("{stem}.docx"),
                            ))
                        }
                        ScanExportFormat::Jpg | ScanExportFormat::Png => {
                            let is_png = fmt == ScanExportFormat::Png;
                            let ext = fmt.ext();
                            if rendered_rgba.len() == 1 {
                                let (rgba, w, h) = &rendered_rgba[0];
                                let bytes = if is_png {
                                    encode_rgba_png(rgba, *w, *h)?
                                } else {
                                    encode_rgba_jpeg(rgba, *w, *h, jpeg_q)?
                                };
                                let mime = if is_png { "image/png" } else { "image/jpeg" };
                                Ok((bytes, mime, format!("{stem}_page_001.{ext}")))
                            } else {
                                let mut zip = ZipBuilder::new();
                                for (idx, (rgba, w, h)) in rendered_rgba.iter().enumerate() {
                                    let bytes = if is_png {
                                        encode_rgba_png(rgba, *w, *h)?
                                    } else {
                                        encode_rgba_jpeg(rgba, *w, *h, jpeg_q)?
                                    };
                                    zip.add_file(&format!("{stem}_page_{:03}.{ext}", idx + 1), bytes);
                                }
                                Ok((
                                    zip.finish(),
                                    "application/zip",
                                    format!("{stem}_{ext}.zip"),
                                ))
                            }
                        }
                    }
                })();

            match export_result {
                Ok((bytes, mime, filename)) => {
                    progress.set(Some(ProgressBubbleState {
                        kind_import: false,
                        format_label: label.clone(),
                        message: format!("Downloading {filename}"),
                        percent: 100,
                        done: true,
                    }));
                    yield_browser_paint().await;
                    let _ = download_bytes(&bytes, mime, &filename);
                    toast.success(format!(
                        "Exported {n} page{} as {label}.",
                        if n == 1 { "" } else { "s" }
                    ));
                    record_and_sync_activity(
                        ActivityEntry {
                            id: next_uid("act"),
                            mode: ToolMode::CamScanner,
                            file_name: filename,
                            timestamp: now_ms(),
                            page_count: Some(n as u32),
                            item_count: Some(n as u32),
                            duration_ms: Some(now_ms().saturating_sub(started)),
                            status: ActivityStatus::Success,
                        },
                        current_uid,
                    );
                    if let Some(win) = web_sys::window() {
                        let cb = wasm_bindgen::closure::Closure::once_into_js(move || {
                            progress.set(None);
                        });
                        let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                            cb.unchecked_ref(),
                            1400,
                        );
                    }
                }
                Err(e) => {
                    toast.error(format!("Export failed: {e}"));
                    progress.set(None);
                }
            }
            busy.set(None);
        });
    };

    let export_active_single = move |as_pdf: bool| {
        let Some(cur) = active_page.get_untracked() else {
            return;
        };
        if busy.get_untracked().is_some() {
            return;
        }
        let page_num = active_page_index.get_untracked() + 1;
        let st = settings.get_untracked();
        let jpeg_q = compression
            .get_untracked()
            .map(|c| c.quality)
            .unwrap_or_else(|| base_jpeg_quality(&st));
        let stem = {
            let s = sanitize_export_stem(&doc_name.get_untracked());
            if s.is_empty() {
                "scanned_document".to_string()
            } else {
                s
            }
        };
        match render_scan_page_rgba(&cur, false, 0) {
            Ok((rgba, _, w, h)) => {
                if as_pdf {
                    let img_w_pt = ((w as f32) * 0.75).max(20.0);
                    let img_h_pt = ((h as f32) * 0.75).max(20.0);
                    match PdfImagePage::from_rgba(&rgba, w, h, img_w_pt, img_h_pt, jpeg_q) {
                        Ok(pdf_p) => {
                            let bytes = build_pdf_from_pages(&[pdf_p], &[]);
                            let fname = format!("{stem}_page_{page_num:03}.pdf");
                            let _ = download_bytes(&bytes, "application/pdf", &fname);
                            toast.success(format!("Exported page {page_num} as PDF."));
                        }
                        Err(e) => toast.error(format!("PDF export failed: {e}")),
                    }
                } else {
                    match encode_rgba_jpeg(&rgba, w, h, jpeg_q) {
                        Ok(bytes) => {
                            let fname = format!("{stem}_page_{page_num:03}.jpg");
                            let _ = download_bytes(&bytes, "image/jpeg", &fname);
                            toast.success(format!("Exported page {page_num} as JPG."));
                        }
                        Err(e) => toast.error(format!("JPG export failed: {e}")),
                    }
                }
            }
            Err(e) => toast.error(format!("Render failed: {e}")),
        }
    };

    let can_web_share = Signal::derive(move || {
        web_sys::window()
            .map(|w| {
                js_sys::Reflect::has(&w.navigator(), &wasm_bindgen::JsValue::from_str("share"))
                    .unwrap_or(false)
            })
            .unwrap_or(false)
    });

    let share_pdf_document = move || {
        let snapshot = pages.get_untracked();
        if snapshot.is_empty() || busy.get_untracked().is_some() {
            return;
        }
        let st = settings.get_untracked();
        let jpeg_q = compression
            .get_untracked()
            .map(|c| c.quality)
            .unwrap_or_else(|| base_jpeg_quality(&st));
        let title = doc_name.get_untracked();
        let stem = {
            let s = sanitize_export_stem(&title);
            if s.is_empty() {
                "scanned_document".to_string()
            } else {
                s
            }
        };
        wasm_bindgen_futures::spawn_local(async move {
            busy.set(Some("Preparing PDF to share…".to_string()));
            yield_browser_paint().await;
            let mut pdf_pages = Vec::with_capacity(snapshot.len());
            for p in &snapshot {
                if let Ok((rgba, _, w, h)) = render_scan_page_rgba(p, false, 0) {
                    let pw = ((w as f32) * 0.75).max(20.0);
                    let ph = ((h as f32) * 0.75).max(20.0);
                    if let Ok(pp) = PdfImagePage::from_rgba(&rgba, w, h, pw, ph, jpeg_q) {
                        pdf_pages.push(pp);
                    }
                }
            }
            busy.set(None);
            if pdf_pages.is_empty() {
                return;
            }
            let pdf_bytes = build_pdf_from_pages(&pdf_pages, &[]);
            let fname = format!("{stem}.pdf");
            if let Some(win) = web_sys::window() {
                let nav = win.navigator();
                let u8arr = js_sys::Uint8Array::from(pdf_bytes.as_slice());
                let parts = js_sys::Array::of1(&u8arr);
                let bag = web_sys::FilePropertyBag::new();
                bag.set_type("application/pdf");
                if let Ok(file) =
                    web_sys::File::new_with_u8_array_sequence_and_options(&parts, &fname, &bag)
                {
                    let files_arr = js_sys::Array::of1(&file);
                    let share_data = js_sys::Object::new();
                    let _ = js_sys::Reflect::set(
                        &share_data,
                        &wasm_bindgen::JsValue::from_str("title"),
                        &wasm_bindgen::JsValue::from_str(&title),
                    );
                    let _ = js_sys::Reflect::set(
                        &share_data,
                        &wasm_bindgen::JsValue::from_str("files"),
                        &files_arr,
                    );
                    if let Ok(share_fn_val) =
                        js_sys::Reflect::get(&nav, &wasm_bindgen::JsValue::from_str("share"))
                    {
                        if let Ok(share_fn) = share_fn_val.dyn_into::<js_sys::Function>() {
                            if let Ok(prom_val) = share_fn.call1(&nav, &share_data) {
                                if let Ok(prom) = prom_val.dyn_into::<js_sys::Promise>() {
                                    let _ = JsFuture::from(prom).await;
                                    return;
                                }
                            }
                        }
                    }
                }
            }
            let _ = download_bytes(&pdf_bytes, "application/pdf", &fname);
        });
    };

    let magnifier_point = Signal::derive(move || -> Option<Pt2> {
        if !crop_mode.get() {
            return None;
        }
        let q = crop_draft.get();
        match crop_drag.get()? {
            CropDragState::Corner(c) => Some(corner_get(&q, c)),
            CropDragState::Edge { edge, .. } => {
                let (ca, cb) = edge_corners(edge);
                let a = corner_get(&q, ca);
                let b = corner_get(&q, cb);
                Some(Pt2 {
                    x: (a.x + b.x) * 0.5,
                    y: (a.y + b.y) * 0.5,
                })
            }
        }
    });

    let magnifier_rgba_source = Signal::derive(move || -> Option<(Vec<u8>, u32, u32)> {
        if !crop_mode.get() {
            return None;
        }
        cached_live_rgba
            .get()
            .map(|(rgba, _, w, h)| (rgba, w, h))
    });

    let redo_count = Signal::derive(move || {
        let aid = active_page.get().map(|p| p.id);
        aid.and_then(|id| erase_redo_stacks.get().get(&id).map(|v| v.len()))
            .unwrap_or(0)
    });

    view! {
        <>
            {/* Hidden multi-file picker shared across landing & workspace */}
            <input
                node_ref=file_input_ref
                type="file"
                accept="image/*,application/pdf,.pdf,.zip,application/zip"
                multiple
                hidden
                on:change=move |ev| {
                    if let Some(input) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                        if let Some(fl) = input.files() {
                            handle_file_list(fl);
                        }
                        input.set_value("");
                    }
                }
            />

            {move || {
                let page_list = pages.get();
                let is_cam = camera_active.get();
                let is_arranging = arranging.get();

                if page_list.is_empty() || is_cam {
                    view! {
                        <div class="scanner-page animate-fadeIn">
                            <ScannerProgressBubble progress=progress />
                            {move || busy.get().map(|b| view! {
                                <div class="scanner-busy" role="status">
                                    <Icon kind=IconKind::Loader2 size=15 class="spin" />
                                    <span>{b}</span>
                                </div>
                            })}

                            {if is_cam {
                                view! {
                                    <div class="scanner-camera">
                                        <video node_ref=video_ref playsinline muted class="scanner-camera-video" />
                                        <div class="scanner-camera-hint">"Position the page inside the frame, then tap the shutter."</div>
                                        <div class="scanner-camera-actions">
                                            <button type="button" class="btn quiet btn-sm" on:click=move |_| stop_camera()>
                                                <Icon kind=IconKind::X size=15 /><span>"Done"</span>
                                            </button>
                                            <button
                                                type="button"
                                                class="scanner-shutter"
                                                aria-label="Capture page"
                                                title="Capture page"
                                                on:click=capture_camera_frame
                                            >
                                                <Icon kind=IconKind::ScanLine size=24 />
                                            </button>
                                            <button
                                                type="button"
                                                class="btn quiet btn-sm"
                                                title="Upload images or a PDF instead"
                                                on:click=move |_| {
                                                    if let Some(inp) = camera_file_input_ref.get() {
                                                        inp.click();
                                                    }
                                                }
                                            >
                                                <Icon kind=IconKind::ImagePlus size=15 /><span>"Upload"</span>
                                            </button>
                                        </div>
                                        {(!page_list.is_empty()).then(|| view! {
                                            <div class="scanner-camera-count chip accent">
                                                {format!("{} page{} captured", page_list.len(), if page_list.len() == 1 { "" } else { "s" })}
                                            </div>
                                        })}
                                        <input
                                            node_ref=camera_file_input_ref
                                            type="file"
                                            accept="image/*,application/pdf,.pdf"
                                            multiple
                                            hidden
                                            on:change=move |ev| {
                                                if let Some(input) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                                    if let Some(fl) = input.files() {
                                                        handle_file_list(fl);
                                                    }
                                                    input.set_value("");
                                                }
                                            }
                                        />
                                    </div>
                                }.into_any()
                            } else {
                                view! {
                                    <div
                                        class=move || if landing_drag_over.get() { "scanner-landing drag" } else { "scanner-landing" }
                                        on:dragover=move |ev| {
                                            ev.prevent_default();
                                            landing_drag_over.set(true);
                                        }
                                        on:dragleave=move |_| landing_drag_over.set(false)
                                        on:drop=move |ev| {
                                            ev.prevent_default();
                                            landing_drag_over.set(false);
                                            if let Some(dt) = ev.data_transfer() {
                                                if let Some(fl) = dt.files() {
                                                    handle_file_list(fl);
                                                }
                                            }
                                        }
                                    >
                                        <span class="scanner-landing-icon ch-tint-4">
                                            <Icon kind=IconKind::Camera size=26 />
                                        </span>
                                        <h2>"Cam scanner"</h2>
                                        <p>
                                            "Photograph a page, or upload images or a PDF. Edges are detected, perspective is corrected, and scanner filters make it look like a real office scan — all locally in your browser."
                                        </p>
                                        <div class="scanner-landing-actions">
                                            <button type="button" class="btn primary" on:click=move |_| start_camera()>
                                                <Icon kind=IconKind::Camera size=16 /><span>"Use camera"</span>
                                            </button>
                                            <button
                                                type="button"
                                                class="btn secondary"
                                                on:click=move |_| {
                                                    if let Some(inp) = file_input_ref.get() {
                                                        inp.click();
                                                    }
                                                }
                                            >
                                                <Icon kind=IconKind::ImagePlus size=16 /><span>"Upload images / PDF"</span>
                                            </button>
                                        </div>
                                        {move || camera_error.get().map(|err| view! {
                                            <div class="scanner-camera-error" role="alert">
                                                <Icon kind=IconKind::TriangleAlert size=15 />
                                                <span>{err}</span>
                                            </div>
                                        })}
                                        <span class="scanner-landing-hint">
                                            "or drop images / a PDF here · JPG, PNG, PDF · multi-page supported"
                                        </span>
                                    </div>
                                }.into_any()
                            }}
                        </div>
                    }.into_any()
                } else if is_arranging {
                    let selected_arrange = arrange_selected_id
                        .get()
                        .and_then(|id| page_list.iter().find(|p| p.id == id).cloned())
                        .or_else(|| page_list.first().cloned());
                    view! {
                        <div class="scanner-page animate-fadeIn">
                            <ScannerProgressBubble progress=progress />
                            <div class="scanner-arrange-head">
                                <div>
                                    <h2 class="scanner-arrange-title">"Rearrange pages"</h2>
                                    <span class="text-secondary text-[12.5px]">
                                        {format!(
                                            "Drag pages into the order you want — or use the arrows on each page. {} page{}.",
                                            page_list.len(),
                                            if page_list.len() == 1 { "" } else { "s" }
                                        )}
                                    </span>
                                </div>
                                <div class="flex items-center gap-2">
                                    <button
                                        type="button"
                                        class="btn quiet btn-sm"
                                        disabled=move || busy.get().is_some()
                                        title="Automatically detect orientation and rotate all pages upright"
                                        on:click=auto_orient_all
                                    >
                                        <Icon kind=IconKind::Compass size=14 /><span>"Auto orient all"</span>
                                    </button>
                                    <button
                                        type="button"
                                        class="btn primary btn-sm"
                                        on:click=move |_| {
                                            if let Some(sel) = arrange_selected_id.get_untracked() {
                                                active_id.set(Some(sel));
                                            }
                                            arranging.set(false);
                                        }
                                    >
                                        <Icon kind=IconKind::Check size=14 /><span>"Done"</span>
                                    </button>
                                </div>
                            </div>

                            <div class="scanner-arrange-body">
                                <div class="scanner-arrange-grid" role="listbox" aria-label="Pages to rearrange">
                                    {page_list.iter().enumerate().map(|(idx, p)| {
                                        let pid = p.id.clone();
                                        let pid_del = p.id.clone();
                                        let thumb = p.thumb_url.clone();
                                        let rot = p.rotation;
                                        let flabel = filter_label(p.filter);
                                        let is_sel = selected_arrange.as_ref().map(|s| s.id == p.id).unwrap_or(false);
                                        let total_len = page_list.len();
                                        view! {
                                            <div
                                                role="option"
                                                aria-selected=is_sel.to_string()
                                                tabindex="0"
                                                draggable="true"
                                                class=move || {
                                                    let mut cls = String::from("scanner-arrange-tile");
                                                    if is_sel { cls.push_str(" selected"); }
                                                    if drag_index.get() == Some(idx) { cls.push_str(" dragging"); }
                                                    if over_index.get() == Some(idx) && drag_index.get() != Some(idx) {
                                                        cls.push_str(" over");
                                                    }
                                                    cls
                                                }
                                                on:click=move |_| arrange_selected_id.set(Some(pid.clone()))
                                                on:dragstart=move |_| drag_index.set(Some(idx))
                                                on:dragover=move |ev| {
                                                    ev.prevent_default();
                                                    over_index.set(Some(idx));
                                                }
                                                on:drop=move |ev| {
                                                    ev.prevent_default();
                                                    if let Some(from) = drag_index.get_untracked() {
                                                        move_page_to(from, idx);
                                                    }
                                                    drag_index.set(None);
                                                    over_index.set(None);
                                                }
                                                on:dragend=move |_| {
                                                    drag_index.set(None);
                                                    over_index.set(None);
                                                }
                                            >
                                                <span class="scanner-thumb-num">{idx + 1}</span>
                                                <span class="scanner-arrange-img">
                                                    <img
                                                        src=thumb
                                                        alt=format!("Page {} preview", idx + 1)
                                                        draggable="false"
                                                        style=format!("transform: rotate({rot}deg);")
                                                    />
                                                </span>
                                                <span class="scanner-arrange-label">
                                                    {format!("Page {} · {flabel}", idx + 1)}
                                                </span>
                                                <span class="scanner-arrange-actions">
                                                    <button
                                                        type="button"
                                                        title="Move earlier"
                                                        disabled=idx == 0
                                                        on:click=move |ev| {
                                                            ev.stop_propagation();
                                                            if idx > 0 { move_page_to(idx, idx - 1); }
                                                        }
                                                    >
                                                        <Icon kind=IconKind::ArrowLeft size=13 />
                                                    </button>
                                                    <button
                                                        type="button"
                                                        title="Move later"
                                                        disabled=!(idx + 1 < total_len)
                                                        on:click=move |ev| {
                                                            ev.stop_propagation();
                                                            if idx + 1 < total_len { move_page_to(idx, idx + 1); }
                                                        }
                                                    >
                                                        <Icon kind=IconKind::ArrowRight size=13 />
                                                    </button>
                                                    <button
                                                        type="button"
                                                        class="danger-text"
                                                        title="Delete page"
                                                        on:click=move |ev| {
                                                            ev.stop_propagation();
                                                            delete_page(pid_del.clone());
                                                        }
                                                    >
                                                        <Icon kind=IconKind::Trash2 size=13 />
                                                    </button>
                                                </span>
                                                <Icon kind=IconKind::GripVertical size=15 class="scanner-arrange-grip" />
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>

                                {selected_arrange.map(|sel| {
                                    let sel_idx = page_list.iter().position(|x| x.id == sel.id).unwrap_or(0) + 1;
                                    let total_len = page_list.len();
                                    let flabel = filter_label(sel.filter);
                                    let rot = sel.rotation;
                                    let preview_url = render_scan_page_rgba(&sel, false, 640)
                                        .ok()
                                        .and_then(|(rgba, _, w, h)| encode_rgba_jpeg(&rgba, w, h, 84).ok())
                                        .map(|jpg| encode_data_url("image/jpeg", &jpg))
                                        .unwrap_or_else(|| sel.thumb_url.clone());
                                    view! {
                                        <aside class="scanner-arrange-preview" aria-label="Selected page preview">
                                            <div class="scanner-arrange-preview-head">
                                                <strong>{format!("Page {sel_idx} of {total_len}")}</strong>
                                                <span class="text-secondary text-[12px]">{flabel}</span>
                                            </div>
                                            <div class="scanner-arrange-preview-frame">
                                                <img
                                                    src=preview_url
                                                    alt=format!("Full preview of page {sel_idx}")
                                                    draggable="false"
                                                    style=(rot != 0 && sel.quad.is_none()).then(|| format!("transform: rotate({rot}deg);")).unwrap_or_default()
                                                />
                                            </div>
                                            <p class="scanner-side-note">
                                                "Tap a page to preview it here. Drag a page tile or use the arrows to reorder."
                                            </p>
                                        </aside>
                                    }
                                })}
                            </div>
                        </div>
                    }.into_any()
                } else {
                    /* ---------- Main Editor Workspace ---------- */
                    view! {
                        <div
                            class=move || {
                                let mut cls = String::from("scanner-page editor-mode animate-fadeIn");
                                if crop_mode.get() {
                                    cls.push_str(" crop-active");
                                } else if erase_mode.get() {
                                    cls.push_str(" erase-active");
                                }
                                if editor_drag_over.get() {
                                    cls.push_str(" editor-drag-over");
                                }
                                cls
                            }
                            on:dragover=move |ev| {
                                if drag_index.get_untracked().is_none() {
                                    ev.prevent_default();
                                    editor_drag_over.set(true);
                                }
                            }
                            on:dragleave=move |_| editor_drag_over.set(false)
                            on:drop=move |ev| {
                                if drag_index.get_untracked().is_none() {
                                    ev.prevent_default();
                                    editor_drag_over.set(false);
                                    if let Some(dt) = ev.data_transfer() {
                                        if let Some(fl) = dt.files() {
                                            handle_file_list(fl);
                                        }
                                    }
                                }
                            }
                        >
                            <ScannerProgressBubble progress=progress />
                            {move || busy.get().map(|b| view! {
                                <div class="scanner-busy" role="status">
                                    <Icon kind=IconKind::Loader2 size=15 class="spin" />
                                    <span>{b}</span>
                                </div>
                            })}

                            {move || editor_drag_over.get().then(|| view! {
                                <div class="scanner-drop-overlay animate-fadeIn pointer-events-none">
                                    <div class="scanner-drop-overlay-card">
                                        <div class="scanner-drop-overlay-icon">
                                            <Icon kind=IconKind::Plus size=32 />
                                        </div>
                                        <h3 class="text-base font-bold text-ink mb-1">"Add to Scanner"</h3>
                                        <p class="text-xs text-secondary">"Drop image or PDF files to add them as new pages"</p>
                                    </div>
                                </div>
                            })}

                            {/* Top Toolbar */}
                            <div class=move || {
                                if crop_mode.get() || erase_mode.get() {
                                    "scanner-toolbar scanner-toolbar-editing"
                                } else {
                                    "scanner-toolbar"
                                }
                            }>
                                <div class="field-group">
                                    <input
                                        class="scanner-name-input"
                                        type="text"
                                        aria-label="Document name"
                                        placeholder="Document name"
                                        prop:value=move || doc_name.get()
                                        on:input=move |ev| doc_name.set(event_target_value(&ev))
                                    />
                                    <div class="scanner-export-wrap">
                                        <button
                                            type="button"
                                            class="btn primary btn-sm"
                                            aria-haspopup="menu"
                                            aria-expanded=move || export_menu_open.get().to_string()
                                            disabled=move || busy.get().is_some()
                                            on:click=move |_| export_menu_open.update(|o| *o = !*o)
                                        >
                                            {move || if busy.get().is_some() {
                                                view! { <Icon kind=IconKind::Loader2 size=15 class="spin" /> }.into_any()
                                            } else {
                                                view! { <Icon kind=IconKind::Download size=15 /> }.into_any()
                                            }}
                                            <span>
                                                {move || {
                                                    if let Some(p) = progress.get() {
                                                        if !p.kind_import {
                                                            return if p.done {
                                                                "Exported".to_string()
                                                            } else {
                                                                format!("Exporting ({}%)", p.percent)
                                                            };
                                                        }
                                                    }
                                                    busy.get().unwrap_or_else(|| "Export".to_string())
                                                }}
                                            </span>
                                            <Icon kind=IconKind::ChevronDown size=14 class="scanner-export-caret" />
                                        </button>

                                        {move || export_menu_open.get().then(|| view! {
                                            <>
                                                <div class="scanner-menu-backdrop" on:click=move |_| export_menu_open.set(false) />
                                                <div class="scanner-export-menu" role="menu" aria-label="Export format">
                                                    <button
                                                        type="button"
                                                        role="menuitem"
                                                        on:click=move |_| {
                                                            export_menu_open.set(false);
                                                            run_export(ScanExportFormat::Pdf);
                                                        }
                                                    >
                                                        <Icon kind=IconKind::FileText size=15 />
                                                        <span>"Download as PDF"</span>
                                                    </button>
                                                    <button
                                                        type="button"
                                                        role="menuitem"
                                                        on:click=move |_| {
                                                            export_menu_open.set(false);
                                                            run_export(ScanExportFormat::Jpg);
                                                        }
                                                    >
                                                        <Icon kind=IconKind::Image size=15 />
                                                        <span>"Download as JPG"</span>
                                                    </button>
                                                    <button
                                                        type="button"
                                                        role="menuitem"
                                                        on:click=move |_| {
                                                            export_menu_open.set(false);
                                                            run_export(ScanExportFormat::Png);
                                                        }
                                                    >
                                                        <Icon kind=IconKind::Image size=15 />
                                                        <span>"Download as PNG"</span>
                                                    </button>
                                                    <button
                                                        type="button"
                                                        role="menuitem"
                                                        on:click=move |_| {
                                                            export_menu_open.set(false);
                                                            run_export(ScanExportFormat::Docx);
                                                        }
                                                    >
                                                        <Icon kind=IconKind::FileText size=15 />
                                                        <span>"Download as DOCX"</span>
                                                    </button>
                                                    {move || (pages.get().len() > 1).then(|| view! {
                                                        <>
                                                            <button
                                                                type="button"
                                                                role="menuitem"
                                                                on:click=move |_| {
                                                                    export_menu_open.set(false);
                                                                    export_active_single(true);
                                                                }
                                                            >
                                                                <Icon kind=IconKind::FileText size=15 />
                                                                <span>"Current page as PDF"</span>
                                                            </button>
                                                            <button
                                                                type="button"
                                                                role="menuitem"
                                                                on:click=move |_| {
                                                                    export_menu_open.set(false);
                                                                    export_active_single(false);
                                                                }
                                                            >
                                                                <Icon kind=IconKind::Image size=15 />
                                                                <span>"Current page as JPG"</span>
                                                            </button>
                                                        </>
                                                    })}
                                                    {move || can_web_share.get().then(|| view! {
                                                        <button
                                                            type="button"
                                                            role="menuitem"
                                                            on:click=move |_| {
                                                                export_menu_open.set(false);
                                                                share_pdf_document();
                                                            }
                                                        >
                                                            <Icon kind=IconKind::Share2 size=15 />
                                                            <span>"Share PDF…"</span>
                                                        </button>
                                                    })}
                                                </div>
                                            </>
                                        })}
                                    </div>

                                    <button
                                        type="button"
                                        class="icon-button bordered scanner-rename-btn scanner-rename-btn-compact"
                                        aria-label="Rename document"
                                        title="Rename document"
                                        on:click=move |_| {
                                            rename_draft.set(doc_name.get_untracked());
                                            rename_open.set(true);
                                        }
                                    >
                                        <Icon kind=IconKind::Pencil size=15 />
                                    </button>
                                </div>

                                {move || {
                                    if !erase_mode.get() && !crop_mode.get() {
                                        view! {
                                            <div class="field-group">
                                                <button type="button" class="btn secondary btn-sm" on:click=move |_| start_camera()>
                                                    <Icon kind=IconKind::Camera size=15 /><span class="hide-sm">"Camera"</span>
                                                </button>
                                                <button
                                                    type="button"
                                                    class="btn secondary btn-sm"
                                                    on:click=move |_| {
                                                        if let Some(inp) = file_input_ref.get() {
                                                            inp.click();
                                                        }
                                                    }
                                                >
                                                    <Icon kind=IconKind::Plus size=15 /><span class="hide-sm">"Add images / PDF"</span>
                                                </button>
                                                <button
                                                    type="button"
                                                    class="btn secondary btn-sm"
                                                    disabled=move || pages.get().len() < 2
                                                    title="Reorder pages"
                                                    on:click=move |_| {
                                                        arrange_selected_id.set(active_page.get_untracked().map(|p| p.id));
                                                        arranging.set(true);
                                                    }
                                                >
                                                    <Icon kind=IconKind::ListOrdered size=15 /><span class="hide-sm">"Rearrange"</span>
                                                </button>
                                                <button
                                                    type="button"
                                                    class=move || if compression.get().is_some() { "btn btn-sm" } else { "btn secondary btn-sm" }
                                                    aria-label="Compress"
                                                    title=move || match compression.get() {
                                                        Some(c) => format!("Compression on ({}%)", c.level),
                                                        None => "Compress file size".to_string(),
                                                    }
                                                    on:click=move |_| compress_open.set(true)
                                                >
                                                    <Icon kind=IconKind::Minimize2 size=15 /><span class="hide-sm">"Compress"</span>
                                                </button>
                                            </div>
                                        }.into_any()
                                    } else {
                                        let idx = active_page_index.get() + 1;
                                        let tot = pages.get().len();
                                        let is_erase = erase_mode.get();
                                        view! {
                                            <div class="field-group scanner-mode-status">
                                                <span class="scanner-mode-chip">
                                                    {if is_erase {
                                                        view! {
                                                            <>
                                                                <Icon kind=IconKind::Eraser size=13 />
                                                                <span>{format!("Clean up · Page {idx} of {tot}")}</span>
                                                            </>
                                                        }.into_any()
                                                    } else {
                                                        view! {
                                                            <>
                                                                <Icon kind=IconKind::Crop size=13 />
                                                                <span>{format!("Crop · Page {idx} of {tot}")}</span>
                                                            </>
                                                        }.into_any()
                                                    }}
                                                </span>
                                                {move || (crop_mode.get() && snapped_corner.get().is_some() && edge_snapping.get()).then(|| view! {
                                                    <span class="scanner-snap-status" role="status">
                                                        <Icon kind=IconKind::Magnet size=13 />
                                                        <span>"Snap edges"</span>
                                                    </span>
                                                })}
                                            </div>
                                        }.into_any()
                                    }
                                }}
                            </div>

                            {/* Workspace Grid: Preview Column + Side Panel */}
                            <div class="scanner-workspace">
                                <div class="scanner-preview-col">
                                    <div class="scanner-canvas-wrap">
                                        <div class="scanner-canvas-frame">
                                            <canvas node_ref=preview_canvas_ref class="scanner-canvas" aria-label="Scanned page preview" />

                                            {/* Perspective Crop Overlay */}
                                            {move || crop_mode.get().then(|| {
                                                let q = crop_draft.get();
                                                let mask_d = format!(
                                                    "M0 0 H100 V100 H0 Z M{:.3} {:.3} L{:.3} {:.3} L{:.3} {:.3} L{:.3} {:.3} Z",
                                                    q.tl.x * 100.0, q.tl.y * 100.0,
                                                    q.tr.x * 100.0, q.tr.y * 100.0,
                                                    q.br.x * 100.0, q.br.y * 100.0,
                                                    q.bl.x * 100.0, q.bl.y * 100.0,
                                                );
                                                let poly_pts = format!(
                                                    "{:.3},{:.3} {:.3},{:.3} {:.3},{:.3} {:.3},{:.3}",
                                                    q.tl.x * 100.0, q.tl.y * 100.0,
                                                    q.tr.x * 100.0, q.tr.y * 100.0,
                                                    q.br.x * 100.0, q.br.y * 100.0,
                                                    q.bl.x * 100.0, q.bl.y * 100.0,
                                                );
                                                view! {
                                                    <div
                                                        node_ref=crop_layer_ref
                                                        class="scanner-crop-layer"
                                                        role="application"
                                                        aria-label="Crop outline. Drag corner or edge handles."
                                                        on:pointerdown=on_crop_pointer_down
                                                        on:pointermove=on_crop_pointer_move
                                                        on:pointerup=on_crop_pointer_up
                                                        on:pointercancel=on_crop_pointer_up
                                                        on:contextmenu=move |ev| ev.prevent_default()
                                                    >
                                                        <CropMagnifier
                                                            rgba_source=magnifier_rgba_source
                                                            point=magnifier_point
                                                        />
                                                        <svg class="scanner-crop-svg" viewBox="0 0 100 100" preserveAspectRatio="none">
                                                            <path class="scanner-crop-mask" fill-rule="evenodd" d=mask_d />
                                                            <polygon
                                                                class="scanner-crop-polygon"
                                                                points=poly_pts
                                                                fill="none"
                                                                stroke="#22c55e"
                                                                stroke-width="0.8"
                                                                vector-effect="non-scaling-stroke"
                                                            />
                                                            {active_handle.get().is_some().then(|| view! {
                                                                <g class="scanner-crop-grid" stroke="rgba(255, 255, 255, 0.45)" stroke-width="0.5" stroke-dasharray="1.5 1.5" vector-effect="non-scaling-stroke">
                                                                    <line
                                                                        x1=((q.tl.x * 2.0 + q.tr.x) / 3.0 * 100.0).to_string()
                                                                        y1=((q.tl.y * 2.0 + q.tr.y) / 3.0 * 100.0).to_string()
                                                                        x2=((q.bl.x * 2.0 + q.br.x) / 3.0 * 100.0).to_string()
                                                                        y2=((q.bl.y * 2.0 + q.br.y) / 3.0 * 100.0).to_string()
                                                                    />
                                                                    <line
                                                                        x1=((q.tl.x + q.tr.x * 2.0) / 3.0 * 100.0).to_string()
                                                                        y1=((q.tl.y + q.tr.y * 2.0) / 3.0 * 100.0).to_string()
                                                                        x2=((q.bl.x + q.br.x * 2.0) / 3.0 * 100.0).to_string()
                                                                        y2=((q.bl.y + q.br.y * 2.0) / 3.0 * 100.0).to_string()
                                                                    />
                                                                    <line
                                                                        x1=((q.tl.x * 2.0 + q.bl.x) / 3.0 * 100.0).to_string()
                                                                        y1=((q.tl.y * 2.0 + q.bl.y) / 3.0 * 100.0).to_string()
                                                                        x2=((q.tr.x * 2.0 + q.br.x) / 3.0 * 100.0).to_string()
                                                                        y2=((q.tr.y * 2.0 + q.br.y) / 3.0 * 100.0).to_string()
                                                                    />
                                                                    <line
                                                                        x1=((q.tl.x + q.bl.x * 2.0) / 3.0 * 100.0).to_string()
                                                                        y1=((q.tl.y + q.bl.y * 2.0) / 3.0 * 100.0).to_string()
                                                                        x2=((q.tr.x + q.br.x * 2.0) / 3.0 * 100.0).to_string()
                                                                        y2=((q.tr.y + q.br.y * 2.0) / 3.0 * 100.0).to_string()
                                                                    />
                                                                </g>
                                                            })}
                                                            {snapped_corner.get().map(|sc| {
                                                                let spt = corner_get(&q, sc);
                                                                view! {
                                                                    <g class="scanner-snap-reticle">
                                                                        <circle
                                                                            cx=(spt.x * 100.0).to_string()
                                                                            cy=(spt.y * 100.0).to_string()
                                                                            r="3.5"
                                                                            fill="none"
                                                                            stroke="#10b981"
                                                                            stroke-width="1"
                                                                            stroke-dasharray="1.2 1.2"
                                                                            vector-effect="non-scaling-stroke"
                                                                        />
                                                                    </g>
                                                                }
                                                            })}
                                                        </svg>

                                                        {/* 4 Corner Handles */}
                                                        {[
                                                            (QuadCorner::Tl, "Top left"),
                                                            (QuadCorner::Tr, "Top right"),
                                                            (QuadCorner::Br, "Bottom right"),
                                                            (QuadCorner::Bl, "Bottom left"),
                                                        ].into_iter().map(|(c, name)| {
                                                            let pt = corner_get(&q, c);
                                                            let is_act = active_handle.get() == Some(ActiveCropHandle::Corner(c));
                                                            let is_snap = snapped_corner.get() == Some(c);
                                                            let mut cls = String::from("scanner-crop-handle");
                                                            if is_act { cls.push_str(" active"); }
                                                            if is_snap { cls.push_str(" snapped"); }
                                                            view! {
                                                                <button
                                                                    type="button"
                                                                    aria-label=format!("{name} crop corner. Arrow keys move 1px; Shift moves 10px.")
                                                                    class=cls
                                                                    style=format!("left: {:.3}%; top: {:.3}%;", pt.x * 100.0, pt.y * 100.0)
                                                                    on:keydown=move |ev| nudge_crop_corner(ev, c)
                                                                />
                                                            }
                                                        }).collect_view()}

                                                        {/* 4 Mid-Edge Handles */}
                                                        {[
                                                            QuadEdge::Top,
                                                            QuadEdge::Right,
                                                            QuadEdge::Bottom,
                                                            QuadEdge::Left,
                                                        ].into_iter().map(|edge| {
                                                            let (ca, cb) = edge_corners(edge);
                                                            let a = corner_get(&q, ca);
                                                            let b = corner_get(&q, cb);
                                                            let is_act = active_handle.get() == Some(ActiveCropHandle::Edge(edge));
                                                            view! {
                                                                <span
                                                                    class=if is_act { "scanner-crop-handle mid active" } else { "scanner-crop-handle mid" }
                                                                    style=format!("left: {:.3}%; top: {:.3}%;", (a.x + b.x) * 50.0, (a.y + b.y) * 50.0)
                                                                />
                                                            }
                                                        }).collect_view()}
                                                    </div>
                                                }
                                            })}

                                            {/* Clean-up / Stain Eraser Overlay */}
                                            {move || erase_mode.get().then(|| view! {
                                                <div
                                                    node_ref=erase_layer_ref
                                                    class="scanner-erase-layer"
                                                    role="application"
                                                    aria-label="Clean-up stain eraser brush"
                                                    on:pointerdown=on_erase_pointer_down
                                                    on:pointermove=on_erase_pointer_move
                                                    on:pointerup=on_erase_pointer_up
                                                    on:pointercancel=on_erase_pointer_up
                                                    on:pointerleave=move |_| ring_style.set("opacity: 0;".to_string())
                                                >
                                                    <div class="scanner-erase-ring" style=move || ring_style.get() />
                                                </div>
                                            })}
                                        </div>
                                    </div>

                                    {/* Bottom Contextual Action Bar under Canvas */}
                                    {move || {
                                        if crop_mode.get() {
                                            let idx = active_page_index.get() + 1;
                                            let tot = pages.get().len();
                                            view! {
                                                <div class="scanner-crop-actions">
                                                    <div class="scanner-crop-navigation" role="group" aria-label="Crop page navigation">
                                                        <button
                                                            type="button"
                                                            class="scanner-crop-nav"
                                                            disabled=tot < 2
                                                            aria-label="Previous page"
                                                            on:click=move |_| shift_crop_page(-1)
                                                        >
                                                            <Icon kind=IconKind::ChevronLeft size=20 />
                                                        </button>
                                                        <span class="scanner-crop-pagechip">
                                                            {format!("Page {idx} of {tot}")}
                                                        </span>
                                                        <button
                                                            type="button"
                                                            class="scanner-crop-nav"
                                                            disabled=tot < 2
                                                            aria-label="Next page"
                                                            on:click=move |_| shift_crop_page(1)
                                                        >
                                                            <Icon kind=IconKind::ChevronRight size=20 />
                                                        </button>
                                                    </div>
                                                    <span class="scanner-crop-hint scanner-detection-status" role="status">
                                                        {move || if crop_manual.get() {
                                                            "Manual outline · Arrow keys: 1px · Shift + arrow: 10px."
                                                        } else {
                                                            "Drag corners or edges to fine-tune the document outline."
                                                        }}
                                                    </span>
                                                    <div class="spacer" />
                                                    <div class="scanner-crop-tools">
                                                        <button
                                                            type="button"
                                                            class=move || if edge_snapping.get() {
                                                                "btn quiet btn-sm scanner-crop-tool-btn active text-emerald-400"
                                                            } else {
                                                                "btn quiet btn-sm scanner-crop-tool-btn opacity-70"
                                                            }
                                                            on:click=move |_| edge_snapping.update(|v| *v = !*v)
                                                        >
                                                            <Icon kind=IconKind::Magnet size=14 />
                                                            <span class="hide-sm">
                                                                {move || if edge_snapping.get() { "Snap: ON" } else { "Snap: OFF" }}
                                                            </span>
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn quiet btn-sm scanner-crop-tool-btn"
                                                            title="Rotate counter-clockwise 90°"
                                                            on:click=move |_| rotate_active(-1)
                                                        >
                                                            <Icon kind=IconKind::RotateCcw size=14 />
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn quiet btn-sm scanner-crop-tool-btn"
                                                            title="Rotate clockwise 90°"
                                                            on:click=move |_| rotate_active(1)
                                                        >
                                                            <Icon kind=IconKind::RotateCw size=14 />
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn quiet btn-sm scanner-crop-tool-btn"
                                                            title="Auto-detect text direction and orient upright"
                                                            on:click=auto_orient_active
                                                        >
                                                            <Icon kind=IconKind::Compass size=14 />
                                                            <span class="hide-sm">"Auto orient"</span>
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn quiet btn-sm scanner-crop-tool-btn"
                                                            title="Use the whole image"
                                                            on:click=move |_| {
                                                                crop_manual.set(true);
                                                                crop_draft.set(FULL_IMAGE_QUAD);
                                                            }
                                                        >
                                                            <Icon kind=IconKind::Maximize2 size=14 />
                                                            <span class="hide-sm">"Whole image"</span>
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn quiet btn-sm scanner-crop-tool-btn"
                                                            title="Auto-detect page edges"
                                                            on:click=detect_crop_now
                                                        >
                                                            <Icon kind=IconKind::ScanLine size=14 />
                                                            <span class="hide-sm">"Auto detect"</span>
                                                        </button>
                                                    </div>
                                                    <div class="scanner-crop-confirm-actions">
                                                        <button type="button" class="btn quiet btn-sm" on:click=move |_| cancel_crop()>
                                                            <Icon kind=IconKind::X size=14 /><span>"Cancel"</span>
                                                        </button>
                                                        <button type="button" class="btn primary btn-sm scanner-crop-done-btn" on:click=apply_crop>
                                                            <Icon kind=IconKind::Check size=14 /><span>"Done"</span>
                                                        </button>
                                                    </div>
                                                </div>
                                            }.into_any()
                                        } else if erase_mode.get() {
                                            view! {
                                                <div class="scanner-erase-bar" role="toolbar" aria-label="Erase and restore tools">
                                                    <div class="scanner-erase-row-main">
                                                        <div class="scanner-brush-switch" role="group" aria-label="Brush mode">
                                                            <button
                                                                type="button"
                                                                class=move || if cleanup_brush.get() == EraseMode::Erase { "scanner-brush-btn active" } else { "scanner-brush-btn" }
                                                                on:click=move |_| cleanup_brush.set(EraseMode::Erase)
                                                            >
                                                                <Icon kind=IconKind::Eraser size=13 /><span>"Erase"</span>
                                                            </button>
                                                            <button
                                                                type="button"
                                                                class=move || if cleanup_brush.get() == EraseMode::Restore { "scanner-brush-btn active" } else { "scanner-brush-btn" }
                                                                on:click=move |_| cleanup_brush.set(EraseMode::Restore)
                                                            >
                                                                <Icon kind=IconKind::Undo2 size=13 /><span>"Restore"</span>
                                                            </button>
                                                        </div>

                                                        <div class="scanner-erase-sep hide-sm" />

                                                        <div class="scanner-erase-size">
                                                            <span class="scanner-erase-label">"Size"</span>
                                                            <input
                                                                type="range"
                                                                min="8"
                                                                max="60"
                                                                step="2"
                                                                aria-label="Brush size"
                                                                class="scanner-erase-slider"
                                                                prop:value=move || brush_px.get().to_string()
                                                                on:input=move |ev| {
                                                                    if let Ok(v) = event_target_value(&ev).parse::<u32>() {
                                                                        brush_px.set(v.clamp(8, 60));
                                                                    }
                                                                }
                                                            />
                                                            <span class="scanner-erase-val">{move || format!("{}px", brush_px.get())}</span>
                                                        </div>

                                                        <div class="scanner-erase-sep hide-sm" />

                                                        <button
                                                            type="button"
                                                            class=move || if feather_popover_open.get() {
                                                                "btn quiet btn-sm scanner-hardness-btn active"
                                                            } else {
                                                                "btn quiet btn-sm scanner-hardness-btn"
                                                            }
                                                            title="Brush edge hardness (feathering)"
                                                            on:click=move |_| feather_popover_open.update(|o| *o = !*o)
                                                        >
                                                            <Icon kind=IconKind::Feather size=13 />
                                                            <span>{move || format!("{}%", (brush_hardness.get() * 100.0).round() as u32)}</span>
                                                        </button>

                                                        <div class="scanner-erase-sep hide-sm" />

                                                        <div class="hidden md:flex items-center gap-0.5">
                                                            <button
                                                                type="button"
                                                                class="btn quiet btn-sm px-1.5"
                                                                title="Zoom out"
                                                                disabled=move || zoom_pct.get() <= 1.01
                                                                on:click=move |_| zoom_pct.update(|z| *z = (*z / 1.4).clamp(1.0, 8.0))
                                                            >
                                                                <Icon kind=IconKind::ZoomOut size=13 />
                                                            </button>
                                                            <span class="scanner-zoom-label text-xs font-semibold px-1">
                                                                {move || format!("{}%", (zoom_pct.get() * 100.0).round() as u32)}
                                                            </span>
                                                            <button
                                                                type="button"
                                                                class="btn quiet btn-sm px-1.5"
                                                                title="Zoom in"
                                                                disabled=move || !((zoom_pct.get()) < 7.99)
                                                                on:click=move |_| zoom_pct.update(|z| *z = (*z * 1.4).clamp(1.0, 8.0))
                                                            >
                                                                <Icon kind=IconKind::ZoomIn size=13 />
                                                            </button>
                                                            <button
                                                                type="button"
                                                                class="btn quiet btn-sm px-1.5"
                                                                title="Fit page"
                                                                disabled=move || zoom_pct.get() <= 1.01
                                                                on:click=move |_| zoom_pct.set(1.0)
                                                            >
                                                                <Icon kind=IconKind::Maximize2 size=13 />
                                                            </button>
                                                        </div>

                                                        <div class="spacer hide-sm" />

                                                        <div class="scanner-erase-actions">
                                                            <div class="scanner-erase-actions-history">
                                                                <button
                                                                    type="button"
                                                                    class="btn quiet btn-sm"
                                                                    disabled=move || active_page.get().map(|p| p.eraser.is_empty()).unwrap_or(true)
                                                                    on:click=undo_erase
                                                                >
                                                                    <Icon kind=IconKind::Undo2 size=13 /><span>"Undo"</span>
                                                                </button>
                                                                <button
                                                                    type="button"
                                                                    class="btn quiet btn-sm"
                                                                    disabled=move || redo_count.get() == 0
                                                                    on:click=redo_erase
                                                                >
                                                                    <Icon kind=IconKind::Redo2 size=13 /><span>"Redo"</span>
                                                                </button>
                                                                <button
                                                                    type="button"
                                                                    class="btn quiet btn-sm text-danger"
                                                                    disabled=move || active_page.get().map(|p| p.eraser.is_empty()).unwrap_or(true)
                                                                    on:click=clear_erase
                                                                >
                                                                    <Icon kind=IconKind::Trash2 size=13 /><span>"Clear"</span>
                                                                </button>
                                                            </div>
                                                            <button type="button" class="btn primary btn-sm scanner-erase-done" on:click=exit_erase_mode>
                                                                <Icon kind=IconKind::Check size=14 /><span>"Done"</span>
                                                            </button>
                                                        </div>
                                                    </div>

                                                    {move || feather_popover_open.get().then(|| view! {
                                                        <div class="scanner-hardness-drawer animate-fadeIn" role="region" aria-label="Brush hardness settings">
                                                            <div class="scanner-hardness-drawer-title">
                                                                <Icon kind=IconKind::Feather size=13 />
                                                                <span>"Hardness:"</span>
                                                            </div>
                                                            <span class="text-[11px] text-secondary">"Soft"</span>
                                                            <input
                                                                type="range"
                                                                min="0"
                                                                max="1"
                                                                step="0.05"
                                                                aria-label="Brush hardness"
                                                                class="scanner-hardness-slider"
                                                                prop:value=move || brush_hardness.get().to_string()
                                                                on:input=move |ev| {
                                                                    if let Ok(v) = event_target_value(&ev).parse::<f32>() {
                                                                        brush_hardness.set(v.clamp(0.0, 1.0));
                                                                    }
                                                                }
                                                            />
                                                            <span class="text-[11px] text-secondary">"Hard"</span>
                                                            <span class="scanner-erase-val">
                                                                {move || format!("{}%", (brush_hardness.get() * 100.0).round() as u32)}
                                                            </span>
                                                            <button
                                                                type="button"
                                                                class="scanner-hardness-close"
                                                                aria-label="Close hardness slider"
                                                                on:click=move |_| feather_popover_open.set(false)
                                                            >
                                                                <Icon kind=IconKind::X size=14 />
                                                            </button>
                                                        </div>
                                                    })}
                                                </div>
                                            }.into_any()
                                        } else {
                                            view! {
                                                <div class="scanner-page-actions">
                                                    <button type="button" class="btn quiet btn-sm" title="Crop / perspective" on:click=enter_crop_mode>
                                                        <Icon kind=IconKind::Crop size=14 /><span class="hide-sm">"Crop"</span>
                                                    </button>
                                                    <button
                                                        type="button"
                                                        class="btn quiet btn-sm"
                                                        title="Clean up — erase marks and selectively restore erased parts"
                                                        on:click=enter_erase_mode
                                                    >
                                                        <Icon kind=IconKind::Eraser size=14 /><span class="hide-sm">"Clean up"</span>
                                                    </button>
                                                    <button
                                                        type="button"
                                                        class="btn quiet btn-sm"
                                                        title="Rotate counter-clockwise 90°"
                                                        on:click=move |_| rotate_active(-1)
                                                    >
                                                        <Icon kind=IconKind::RotateCcw size=14 />
                                                    </button>
                                                    <button
                                                        type="button"
                                                        class="btn quiet btn-sm"
                                                        title="Rotate 90° clockwise"
                                                        on:click=move |_| rotate_active(1)
                                                    >
                                                        <Icon kind=IconKind::RotateCw size=14 /><span class="hide-sm">"Rotate"</span>
                                                    </button>
                                                    <button
                                                        type="button"
                                                        class="btn quiet btn-sm"
                                                        title="Automatically detect orientation and rotate all pages upright"
                                                        on:click=auto_orient_all
                                                    >
                                                        <Icon kind=IconKind::Compass size=14 /><span class="hide-sm">"Auto-orient all"</span>
                                                    </button>
                                                    <button
                                                        type="button"
                                                        class="btn quiet btn-sm"
                                                        title="Detect page edges and auto-crop all pages"
                                                        on:click=move |_| auto_crop_all()
                                                    >
                                                        <Icon kind=IconKind::ScanLine size=14 /><span class="hide-sm">"Auto-crop all"</span>
                                                    </button>
                                                    <div class="spacer" />
                                                    <button
                                                        type="button"
                                                        class="btn quiet btn-sm danger-text"
                                                        title="Delete this page"
                                                        on:click=move |_| {
                                                            if let Some(cur) = active_page.get_untracked() {
                                                                delete_page(cur.id);
                                                            }
                                                        }
                                                    >
                                                        <Icon kind=IconKind::Trash2 size=14 /><span class="hide-sm">"Delete page"</span>
                                                    </button>
                                                </div>
                                            }.into_any()
                                        }
                                    }}
                                </div>

                                {/* Right Sidebar / Mobile Bottom Sheet: Filters & Adjustments */}
                                {move || sheet_open.get().then(|| view! {
                                    <div class="scanner-sheet-backdrop" on:click=move |_| sheet_open.set(false) />
                                })}

                                <aside class=move || if sheet_open.get() { "scanner-side sheet-open" } else { "scanner-side" }>
                                    <div class="scanner-sheet-head">
                                        <strong>"Filters & Adjust"</strong>
                                        <button type="button" class="btn primary btn-sm" on:click=move |_| sheet_open.set(false)>
                                            <Icon kind=IconKind::Check size=14 /><span>"Done"</span>
                                        </button>
                                    </div>

                                    <section class="scanner-panel">
                                        <h3 class="scanner-panel-title">
                                            <Icon kind=IconKind::ScanLine size=14 />
                                            " Filter"
                                        </h3>
                                        <div class="scanner-filter-grid" role="group" aria-label="Scanner filters">
                                            {FILTER_META.into_iter().map(|(fid, label, hint)| {
                                                view! {
                                                    <button
                                                        type="button"
                                                        class=move || {
                                                            if active_page.get().map(|p| p.filter == fid).unwrap_or(false) {
                                                                "scanner-filter-tile on"
                                                            } else {
                                                                "scanner-filter-tile"
                                                            }
                                                        }
                                                        title=hint
                                                        on:click=move |_| {
                                                            if let Some(cur) = active_page.get_untracked() {
                                                                pages.update(|list| {
                                                                    if let Some(item) = list.iter_mut().find(|p| p.id == cur.id) {
                                                                        item.filter = fid;
                                                                    }
                                                                });
                                                            }
                                                        }
                                                    >
                                                        <span class="scanner-filter-thumb">
                                                            {move || match filter_thumbs.get().get(&fid).cloned() {
                                                                Some(src) => view! { <img src=src alt="" /> }.into_any(),
                                                                None => view! {
                                                                    <span class="scanner-filter-thumb-ph">
                                                                        <Icon kind=IconKind::Loader2 size=14 class="spin" />
                                                                    </span>
                                                                }.into_any(),
                                                            }}
                                                        </span>
                                                        <span class="scanner-filter-name">{label}</span>
                                                    </button>
                                                }
                                            }).collect_view()}
                                        </div>

                                        <p class="scanner-filter-hint">
                                            {move || active_page.get().map(|p| filter_hint(p.filter)).unwrap_or_default()}
                                        </p>

                                        <h3 class="scanner-panel-title" style="margin-top: 1.5rem;">
                                            <Icon kind=IconKind::Sliders size=14 />
                                            " Adjust"
                                        </h3>

                                        <label class="scanner-slider">
                                            <span>"Brightness"</span>
                                            <input
                                                type="range"
                                                min="0"
                                                max="100"
                                                prop:value=move || active_page.get().map(|p| p.adj.brightness.round() as i32).unwrap_or(50).to_string()
                                                on:input=move |ev| {
                                                    if let (Some(cur), Ok(v)) = (active_page.get_untracked(), event_target_value(&ev).parse::<f32>()) {
                                                        pages.update(|list| {
                                                            if let Some(it) = list.iter_mut().find(|p| p.id == cur.id) {
                                                                it.adj.brightness = v;
                                                            }
                                                        });
                                                    }
                                                }
                                            />
                                        </label>
                                        <label class="scanner-slider">
                                            <span>"Contrast"</span>
                                            <input
                                                type="range"
                                                min="0"
                                                max="100"
                                                prop:value=move || active_page.get().map(|p| p.adj.contrast.round() as i32).unwrap_or(50).to_string()
                                                on:input=move |ev| {
                                                    if let (Some(cur), Ok(v)) = (active_page.get_untracked(), event_target_value(&ev).parse::<f32>()) {
                                                        pages.update(|list| {
                                                            if let Some(it) = list.iter_mut().find(|p| p.id == cur.id) {
                                                                it.adj.contrast = v;
                                                            }
                                                        });
                                                    }
                                                }
                                            />
                                        </label>
                                        <label class="scanner-slider">
                                            <span>"Sharpness"</span>
                                            <input
                                                type="range"
                                                min="0"
                                                max="100"
                                                prop:value=move || active_page.get().map(|p| p.adj.sharpen.round() as i32).unwrap_or(0).to_string()
                                                on:input=move |ev| {
                                                    if let (Some(cur), Ok(v)) = (active_page.get_untracked(), event_target_value(&ev).parse::<f32>()) {
                                                        pages.update(|list| {
                                                            if let Some(it) = list.iter_mut().find(|p| p.id == cur.id) {
                                                                it.adj.sharpen = v;
                                                            }
                                                        });
                                                    }
                                                }
                                            />
                                        </label>
                                        <label class="scanner-slider">
                                            <span>"Saturation"</span>
                                            <input
                                                type="range"
                                                min="0"
                                                max="100"
                                                prop:value=move || active_page.get().map(|p| p.adj.saturation.round() as i32).unwrap_or(50).to_string()
                                                on:input=move |ev| {
                                                    if let (Some(cur), Ok(v)) = (active_page.get_untracked(), event_target_value(&ev).parse::<f32>()) {
                                                        pages.update(|list| {
                                                            if let Some(it) = list.iter_mut().find(|p| p.id == cur.id) {
                                                                it.adj.saturation = v;
                                                            }
                                                        });
                                                    }
                                                }
                                            />
                                        </label>

                                        <div class="scanner-panel-actions" style="margin-top: 1rem; border-top: 1px solid var(--line); padding-top: 1rem; display: flex; flex-wrap: wrap; gap: 6px;">
                                            <button
                                                type="button"
                                                class="btn quiet btn-sm"
                                                on:click=move |_| {
                                                    if let Some(cur) = active_page.get_untracked() {
                                                        pages.update(|list| {
                                                            if let Some(it) = list.iter_mut().find(|p| p.id == cur.id) {
                                                                it.adj = ScanAdjustments::default();
                                                            }
                                                        });
                                                    }
                                                }
                                            >
                                                <Icon kind=IconKind::RefreshCcw size=13 /><span>"Reset"</span>
                                            </button>
                                            <button
                                                type="button"
                                                class="btn quiet btn-sm"
                                                on:click=move |_| {
                                                    if let Some(cur) = active_page.get_untracked() {
                                                        pages.update(|list| {
                                                            for it in list.iter_mut() {
                                                                it.filter = cur.filter;
                                                            }
                                                        });
                                                        toast.success("Applied filter to all pages.");
                                                    }
                                                }
                                            >
                                                <Icon kind=IconKind::Copy size=13 /><span>"Filter -> All"</span>
                                            </button>
                                            <button
                                                type="button"
                                                class="btn quiet btn-sm"
                                                on:click=move |_| {
                                                    if let Some(cur) = active_page.get_untracked() {
                                                        pages.update(|list| {
                                                            for it in list.iter_mut() {
                                                                it.adj = cur.adj;
                                                            }
                                                        });
                                                        toast.success("Applied adjustments to all pages.");
                                                    }
                                                }
                                            >
                                                <Icon kind=IconKind::Sliders size=13 /><span>"Adjust -> All"</span>
                                            </button>
                                        </div>
                                    </section>

                                    <p class="scanner-side-note">
                                        "Viewing "
                                        <strong>{move || active_page.get().map(|p| filter_label(p.filter)).unwrap_or("SuperScan")}</strong>
                                        ". Exports always use the full-resolution capture, not the preview."
                                    </p>
                                </aside>
                            </div>

                            {/* Bottom Filmstrip */}
                            {move || (!erase_mode.get() && !crop_mode.get()).then(|| {
                                let list = pages.get();
                                let cur_id = active_page.get().map(|p| p.id);
                                let total_len = list.len();
                                view! {
                                    <div class="scanner-strip" role="listbox" aria-label="Scanned pages">
                                        {list.into_iter().enumerate().map(|(idx, p)| {
                                            let pid = p.id.clone();
                                            let pid_del = p.id.clone();
                                            let is_on = cur_id.as_deref() == Some(p.id.as_str());
                                            let flabel = filter_label(p.filter);
                                            let rot = p.rotation;
                                            let thumb = p.thumb_url;
                                            view! {
                                                <div
                                                    role="option"
                                                    aria-selected=is_on.to_string()
                                                    tabindex="0"
                                                    draggable="true"
                                                    class=move || {
                                                        let mut cls = String::from("scanner-thumb");
                                                        if is_on { cls.push_str(" on"); }
                                                        if drag_index.get() == Some(idx) { cls.push_str(" dragging"); }
                                                        if over_index.get() == Some(idx) && drag_index.get() != Some(idx) {
                                                            cls.push_str(" over");
                                                        }
                                                        cls
                                                    }
                                                    on:click=move |_| active_id.set(Some(pid.clone()))
                                                    on:dragstart=move |_| drag_index.set(Some(idx))
                                                    on:dragover=move |ev| {
                                                        ev.prevent_default();
                                                        over_index.set(Some(idx));
                                                    }
                                                    on:drop=move |ev| {
                                                        ev.prevent_default();
                                                        if let Some(from) = drag_index.get_untracked() {
                                                            move_page_to(from, idx);
                                                        }
                                                        drag_index.set(None);
                                                        over_index.set(None);
                                                    }
                                                    on:dragend=move |_| {
                                                        drag_index.set(None);
                                                        over_index.set(None);
                                                    }
                                                >
                                                    <span class="scanner-thumb-num">{idx + 1}</span>
                                                    <img
                                                        src=thumb
                                                        alt=format!("Page {}", idx + 1)
                                                        draggable="false"
                                                        style=format!("transform: rotate({rot}deg);")
                                                    />
                                                    <span class="scanner-thumb-filter">{flabel}</span>
                                                    <span class="scanner-thumb-actions">
                                                        <button
                                                            type="button"
                                                            title="Move earlier"
                                                            disabled=idx == 0
                                                            on:click=move |ev| {
                                                                ev.stop_propagation();
                                                                if idx > 0 { move_page_to(idx, idx - 1); }
                                                            }
                                                        >
                                                            <Icon kind=IconKind::ArrowLeft size=12 />
                                                        </button>
                                                        <button
                                                            type="button"
                                                            title="Move later"
                                                            disabled=!(idx + 1 < total_len)
                                                            on:click=move |ev| {
                                                                ev.stop_propagation();
                                                                if idx + 1 < total_len { move_page_to(idx, idx + 1); }
                                                            }
                                                        >
                                                            <Icon kind=IconKind::ArrowRight size=12 />
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="danger-text"
                                                            title="Delete page"
                                                            on:click=move |ev| {
                                                                ev.stop_propagation();
                                                                delete_page(pid_del.clone());
                                                            }
                                                        >
                                                            <Icon kind=IconKind::Trash2 size=12 />
                                                        </button>
                                                    </span>
                                                </div>
                                            }
                                        }).collect_view()}

                                        <button
                                            type="button"
                                            class="scanner-thumb scanner-thumb-add"
                                            title="Add images or a PDF"
                                            aria-label="Add more pages"
                                            on:click=move |_| {
                                                if let Some(inp) = file_input_ref.get() {
                                                    inp.click();
                                                }
                                            }
                                        >
                                            <Icon kind=IconKind::Plus size=20 />
                                        </button>
                                    </div>
                                }
                            })}

                            {/* Mobile Bottom Action Bar */}
                            <div class="scanner-mobile-bar" role="toolbar" aria-label="Scan actions">
                                <button
                                    type="button"
                                    class="bar-btn"
                                    title="Back"
                                    on:click=move |_| {
                                        if crop_mode.get_untracked() {
                                            cancel_crop();
                                        } else if erase_mode.get_untracked() {
                                            stroke_draft.set(None);
                                            feather_popover_open.set(false);
                                            zoom_pct.set(1.0);
                                            erase_mode.set(false);
                                        } else if sheet_open.get_untracked() {
                                            sheet_open.set(false);
                                        } else {
                                            on_change_mode.run(AppMode::Dashboard);
                                        }
                                    }
                                >
                                    <Icon kind=IconKind::ArrowLeft size=20 />
                                    <span>"Back"</span>
                                </button>
                                <button type="button" class="bar-btn" on:click=enter_crop_mode>
                                    <Icon kind=IconKind::Crop size=20 /><span>"Crop"</span>
                                </button>
                                <button
                                    type="button"
                                    class=move || if sheet_open.get() { "bar-btn active" } else { "bar-btn" }
                                    on:click=move |_| sheet_open.update(|o| *o = !*o)
                                >
                                    <Icon kind=IconKind::Sliders size=20 />
                                    <span class="bar-label-wrap">"Filters & Adjust"</span>
                                </button>
                                <button type="button" class="bar-btn" on:click=enter_erase_mode>
                                    <Icon kind=IconKind::Eraser size=20 /><span>"Erase"</span>
                                </button>
                                <div class="scanner-export-wrap up">
                                    <button
                                        type="button"
                                        class="bar-btn primary"
                                        on:click=move |_| export_menu_open.update(|o| *o = !*o)
                                    >
                                        <Icon kind=IconKind::Download size=20 />
                                        <span>"Export"</span>
                                    </button>
                                </div>
                            </div>

                            {/* Compress Modal */}
                            {move || compress_open.get().then(|| view! {
                                <CompressDialog
                                    format=export_format.get()
                                    base_quality=base_jpeg_quality(&settings.get())
                                    current=compression.get()
                                    pages=pages.get()
                                    on_apply=Callback::new(move |s: Option<CompressionSettings>| {
                                        compression.set(s);
                                        compress_open.set(false);
                                        if s.is_some() {
                                            toast.success("Compression will be applied to your next export.");
                                        } else {
                                            toast.success("Compression removed.");
                                        }
                                    })
                                    on_close=Callback::new(move |_| compress_open.set(false))
                                />
                            })}

                            {/* Rename Modal (for mobile compact pencil button) */}
                            {move || rename_open.get().then(|| view! {
                                <Modal
                                    title="Rename document"
                                    close_label="Close rename dialog"
                                    width="sm"
                                    on_close=Callback::new(move |_| rename_open.set(false))
                                    footer=Box::new(move || view! {
                                        <button type="button" class="btn secondary btn-sm" on:click=move |_| rename_open.set(false)>
                                            "Cancel"
                                        </button>
                                        <button
                                            type="button"
                                            class="btn primary btn-sm"
                                            on:click=move |_| {
                                                let trimmed = rename_draft.get_untracked().trim().to_string();
                                                if !trimmed.is_empty() {
                                                    doc_name.set(trimmed);
                                                }
                                                rename_open.set(false);
                                            }
                                        >
                                            "Save"
                                        </button>
                                    }.into_any())
                                >
                                    <label class="field-label" for="scanner-rename-dialog-input">"Document name"</label>
                                    <input
                                        id="scanner-rename-dialog-input"
                                        type="text"
                                        class="input w-full"
                                        prop:value=move || rename_draft.get()
                                        on:input=move |ev| rename_draft.set(event_target_value(&ev))
                                        on:keydown=move |ev: web_sys::KeyboardEvent| {
                                            if ev.key() == "Enter" && !ev.is_composing() && ev.key_code() != 229 {
                                                ev.prevent_default();
                                                let trimmed = rename_draft.get_untracked().trim().to_string();
                                                if !trimmed.is_empty() {
                                                    doc_name.set(trimmed);
                                                }
                                                rename_open.set(false);
                                            }
                                        }
                                    />
                                </Modal>
                            })}
                        </div>
                    }.into_any()
                }
            }}
        </>
    }
}

/// Single-threaded WASM Send+Sync wrapper for `web_sys::MediaStream` stored inside Leptos signals.
#[derive(Clone)]
struct SendWrapperStream(web_sys::MediaStream);
// SAFETY: `wasm32-unknown-unknown` browser UI runs on a single thread.
unsafe impl Send for SendWrapperStream {}
unsafe impl Sync for SendWrapperStream {}
