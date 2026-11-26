use super::*;
use crate::pdf_interop::{ExtractedPageText, OpenedPdfInfo, PdfOutlineEntry};
use js_sys::{Array, Uint8Array};
use pdf_studio_core::question_detector::TextItemBounds;
use std::{cell::Cell, collections::HashMap};
use web_sys::Blob;

const CDN_BASE: &str = "https://cdn.jsdelivr.net/npm/pdfjs-dist@4.10.38";

thread_local! {
    static MODULE: RefCell<Option<Promise>> = const { RefCell::new(None) };
    static DOCUMENTS: RefCell<HashMap<u32, JsValue>> = RefCell::new(HashMap::new());
    static NEXT_HANDLE: Cell<u32> = const { Cell::new(1) };
}

async fn module() -> JsResult<JsValue> {
    load_once(&MODULE, async {
        let module = JsFuture::from(import_module(&format!("{CDN_BASE}/build/pdf.min.mjs"))).await?;
        set(
            &get(&module, "GlobalWorkerOptions")?,
            "workerSrc",
            &JsValue::from_str(&format!("{CDN_BASE}/build/pdf.worker.min.mjs")),
        )?;
        Ok(module)
    })
    .await
}

fn message(error: JsValue) -> String {
    get(&error, "message")
        .ok()
        .and_then(|value| value.as_string())
        .or_else(|| error.as_string())
        .unwrap_or_else(|| format!("{error:?}"))
}

fn document(handle: u32) -> JsResult<JsValue> {
    DOCUMENTS
        .with(|docs| docs.borrow().get(&handle).cloned())
        .ok_or_else(|| JsValue::from_str("PDF handle closed"))
}

async fn page(doc: &JsValue, number: u32) -> JsResult<JsValue> {
    resolve(method(doc, "getPage")?.call1(doc, &JsValue::from(number))?).await
}

fn viewport(page: &JsValue, scale: f64) -> JsResult<JsValue> {
    let settings = options(&[("scale", &JsValue::from_f64(scale))])?;
    method(page, "getViewport")?.call1(page, &settings)
}

async fn outline_page(doc: &JsValue, item: &JsValue) -> JsResult<u32> {
    let dest = get(item, "dest")?;
    let dest = if dest.is_string() {
        resolve(method(doc, "getDestination")?.call1(doc, &dest)?).await?
    } else {
        dest
    };
    let reference = dest.dyn_into::<Array>()?.get(0);
    if !reference.is_truthy() {
        return Ok(0);
    }
    let index = resolve(method(doc, "getPageIndex")?.call1(doc, &reference)?).await?;
    Ok(index.as_f64().map_or(0, |n| n as u32 + 1))
}

async fn outlines(doc: &JsValue, items: &Array, depth: u32, out: &mut Vec<PdfOutlineEntry>) {
    for item in items.iter() {
        let page_number = outline_page(doc, &item).await.unwrap_or(0);
        if let Some(title) = get(&item, "title").ok().and_then(|v| v.as_string()) {
            if !title.is_empty() && page_number > 0 {
                out.push(PdfOutlineEntry {
                    title: title.trim().into(),
                    page_number,
                    depth,
                });
            }
        }
        if depth == 0 {
            if let Some(children) = get(&item, "items").ok().and_then(|v| v.dyn_into::<Array>().ok()) {
                Box::pin(outlines(doc, &children, depth + 1, out)).await;
            }
        }
    }
}

async fn load_document(data: Uint8Array) -> JsResult<JsValue> {
    let lib = module().await?;
    let settings = options(&[
        ("data", &data),
        ("cMapUrl", &JsValue::from_str(&format!("{CDN_BASE}/cmaps/"))),
        ("cMapPacked", &JsValue::TRUE),
        ("standardFontDataUrl", &JsValue::from_str(&format!("{CDN_BASE}/standard_fonts/"))),
        ("wasmUrl", &JsValue::from_str(&format!("{CDN_BASE}/wasm/"))),
    ])?;
    let task = method(&lib, "getDocument")?.call1(&lib, &settings)?;
    resolve(get(&task, "promise")?).await
}

fn register_document(doc: JsValue) -> JsResult<(u32, u32)> {
    let num_pages = number(&doc, "numPages")? as u32;
    let handle = NEXT_HANDLE.with(|next| {
        let handle = next.get();
        next.set(handle.wrapping_add(1));
        handle
    });
    DOCUMENTS.with(|docs| docs.borrow_mut().insert(handle, doc));
    Ok((handle, num_pages))
}

pub(in crate::pdf_interop) async fn open_raster_document(
    data: Uint8Array,
) -> Result<(u32, u32), String> {
    let doc = load_document(data).await.map_err(message)?;
    register_document(doc).map_err(message)
}

pub(in crate::pdf_interop) async fn open_document(bytes: &[u8]) -> Result<OpenedPdfInfo, String> {
    async fn open(bytes: &[u8]) -> JsResult<OpenedPdfInfo> {
        let doc = load_document(Uint8Array::from(bytes)).await?;
        let mut entries = Vec::new();
        if let Ok(result) = async { resolve(method(&doc, "getOutline")?.call0(&doc)?).await }.await {
            if let Ok(raw) = result.dyn_into::<Array>() {
                outlines(&doc, &raw, 0, &mut entries).await;
            }
        }
        let (base_width, base_height) = async {
            let vp = viewport(&page(&doc, 1).await?, 1.0)?;
            Ok::<_, JsValue>((number(&vp, "width")?, number(&vp, "height")?))
        }
        .await
        .unwrap_or((612.0, 792.0));
        let (handle, num_pages) = register_document(doc)?;
        Ok(OpenedPdfInfo { handle, num_pages, base_width, base_height, outlines: entries })
    }
    open(bytes).await.map_err(message)
}

pub(in crate::pdf_interop) fn close_document(handle: u32) {
    if let Some(doc) = DOCUMENTS.with(|docs| docs.borrow_mut().remove(&handle)) {
        wasm_bindgen_futures::spawn_local(async move {
            let _ = async { resolve(method(&doc, "destroy")?.call0(&doc)?).await }.await;
        });
    }
}

pub(in crate::pdf_interop) async fn extract_text(handle: u32, page_number: u32, scale: f64) -> Result<ExtractedPageText, String> {
    async {
        let page = page(&document(handle)?, page_number).await?;
        let vp = viewport(&page, scale)?;
        let result = resolve(method(&page, "getTextContent")?.call0(&page)?).await?;
        let items = get(&result, "items")?.dyn_into::<Array>()?;
        let point = method(&vp, "convertToViewportPoint")?;
        let mut bounds = Vec::new();
        for item in items.iter() {
            let Some(text) = get(&item, "str")?.as_string().filter(|s| !s.trim().is_empty()) else { continue };
            let tx = get(&item, "transform")?;
            let val = |i| Reflect::get(&tx, &JsValue::from(i)).ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
            let xy = point.call2(&vp, &JsValue::from_f64(val(4u32)), &JsValue::from_f64(val(5)))?.dyn_into::<Array>()?;
            let Some((x, y)) = xy.get(0).as_f64().zip(xy.get(1).as_f64()) else { continue };
            let height = val(2).hypot(val(3));
            let fallback_height = number(&item, "height").ok().filter(|n| *n != 0.0).unwrap_or(12.0);
            let font_height = ((if height > 0.0 { height } else { fallback_height }) * scale).max(8.0);
            let width = number(&item, "width").ok().filter(|n| *n != 0.0).unwrap_or_else(|| (text.encode_utf16().count() * 5) as f64);
            bounds.push(TextItemBounds {
                text,
                pixel_xmin: x,
                pixel_ymin: (y - font_height).max(0.0),
                pixel_xmax: x + (width * scale).max(4.0),
                pixel_ymax: y + font_height * 0.25,
            });
        }
        Ok(ExtractedPageText {
            width: number(&vp, "width")?.round() as u32,
            height: number(&vp, "height")?.round() as u32,
            items: bounds,
        })
    }
    .await
    .map_err(message)
}

async fn render(page: &JsValue, vp: &JsValue) -> JsResult<ScratchCanvas> {
    let canvas = ScratchCanvas::new((number(vp, "width")? as u32).max(1), (number(vp, "height")? as u32).max(1))?;
    let ctx = canvas_context(&canvas.0, "alpha", false)?;
    ctx.set_fill_style_str("#ffffff");
    ctx.fill_rect(0.0, 0.0, f64::from(canvas.0.width()), f64::from(canvas.0.height()));
    let settings = options(&[("canvasContext", &ctx), ("viewport", vp)])?;
    let task = method(page, "render")?.call1(page, &settings)?;
    resolve(get(&task, "promise")?).await?;
    Ok(canvas)
}

pub(in crate::pdf_interop) async fn render_to_canvas(handle: u32, page_number: u32, scale: f64, canvas: &HtmlCanvasElement) -> Result<(), String> {
    async {
        let page = page(&document(handle)?, page_number).await?;
        let dpr = web_sys::window().map_or(1.0, |w| w.device_pixel_ratio()).min(2.0);
        let vp = viewport(&page, scale * dpr)?;
        let source = render(&page, &vp).await?;
        canvas.set_width(source.0.width());
        canvas.set_height(source.0.height());
        canvas.style().set_property("width", &format!("{}px", (number(&vp, "width")? / dpr).floor()))?;
        canvas.style().set_property("height", &format!("{}px", (number(&vp, "height")? / dpr).floor()))?;
        canvas_context(canvas, "alpha", false)?.draw_image_with_html_canvas_element(&source.0, 0.0, 0.0)
    }
    .await
    .map_err(message)
}

pub(in crate::pdf_interop) async fn render_jpeg(handle: u32, page_number: u32, scale: f64, max_edge: u32, quality: f64) -> Result<Vec<u8>, String> {
    async {
        let page = page(&document(handle)?, page_number).await?;
        let result = async {
            let mut vp = viewport(&page, scale)?;
            let edge = number(&vp, "width")?.max(number(&vp, "height")?);
            if max_edge > 0 && edge > f64::from(max_edge) {
                vp = viewport(&page, scale * f64::from(max_edge) / edge)?;
            }
            let canvas = render(&page, &vp).await?;
            let quality = if quality > 0.0 && quality <= 1.0 { quality } else { 0.95 };
            let promise = Promise::new(&mut |resolve, reject| {
                if let Err(error) = canvas.0.to_blob_with_type_and_encoder_options(&resolve, "image/jpeg", &JsValue::from_f64(quality)) {
                    let _ = reject.call1(&JsValue::UNDEFINED, &error);
                }
            });
            let blob = JsFuture::from(promise).await?.dyn_into::<Blob>()?;
            let data = JsFuture::from(blob.array_buffer()).await?;
            Ok(Uint8Array::new(&data).to_vec())
        }
        .await;
        if let Ok(cleanup) = method(&page, "cleanup") {
            let _ = cleanup.call0(&page);
        }
        result
    }
    .await
    .map_err(message)
}
