pub(super) mod orientation;
pub(super) mod pdf;

use js_sys::{Function, Object, Promise, Reflect};
use std::{cell::RefCell, future::Future, thread::LocalKey};
use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::{future_to_promise, JsFuture};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

#[wasm_bindgen(inline_js = r#"
export const importBrowserModule = url => import(url);
export const yieldToMain = () => new Promise(resolve => {
  if (typeof requestAnimationFrame === 'function') {
    requestAnimationFrame(() => setTimeout(resolve, 0));
  } else {
    setTimeout(resolve, 0);
  }
});
export const isCrossOriginIsolated = () => Boolean(globalThis.crossOriginIsolated);
export const hardwareConcurrency = () => Math.max(1, Math.min(4, Number(globalThis.navigator?.hardwareConcurrency) || 1));
"#)]
extern "C" {
    #[wasm_bindgen(js_name = importBrowserModule)]
    pub(super) fn import_module(url: &str) -> Promise;
    #[wasm_bindgen(js_name = yieldToMain)]
    fn yield_to_main_promise() -> Promise;
    #[wasm_bindgen(js_name = isCrossOriginIsolated)]
    pub(super) fn is_cross_origin_isolated() -> bool;
    #[wasm_bindgen(js_name = hardwareConcurrency)]
    pub(super) fn hardware_concurrency() -> u32;
}

pub(crate) async fn yield_to_main() {
    let _ = JsFuture::from(yield_to_main_promise()).await;
}

type JsResult<T> = Result<T, JsValue>;

async fn load_once(
    cache: &'static LocalKey<RefCell<Option<Promise>>>,
    init: impl Future<Output = JsResult<JsValue>> + 'static,
) -> JsResult<JsValue> {
    let promise = cache.with(|cell| {
        cell.borrow_mut()
            .get_or_insert_with(|| {
                future_to_promise(async move {
                    let result = init.await;
                    if result.is_err() {
                        cache.with(|cell| cell.replace(None));
                    }
                    result
                })
            })
            .clone()
    });
    JsFuture::from(promise).await
}

fn get(target: &JsValue, key: &str) -> JsResult<JsValue> {
    Reflect::get(target, &JsValue::from_str(key))
}

fn set(target: &JsValue, key: &str, value: &JsValue) -> JsResult<()> {
    if Reflect::set(target, &JsValue::from_str(key), value)? {
        Ok(())
    } else {
        Err(JsValue::from_str(key))
    }
}

fn options(entries: &[(&str, &JsValue)]) -> JsResult<Object> {
    let obj = Object::new();
    for (key, value) in entries {
        set(&obj, key, value)?;
    }
    Ok(obj)
}

fn method(target: &JsValue, name: &str) -> JsResult<Function> {
    get(target, name)?.dyn_into::<Function>()
}

async fn resolve(value: JsValue) -> JsResult<JsValue> {
    JsFuture::from(Promise::resolve(&value)).await
}

fn number(target: &JsValue, key: &str) -> JsResult<f64> {
    get(target, key)?
        .as_f64()
        .ok_or_else(|| JsValue::from_str(key))
}

fn canvas() -> JsResult<HtmlCanvasElement> {
    web_sys::window()
        .and_then(|win| win.document())
        .ok_or_else(|| JsValue::from_str("Document unavailable"))?
        .create_element("canvas")?
        .dyn_into()
        .map_err(Into::into)
}

fn canvas_context(canvas: &HtmlCanvasElement, key: &str, value: bool) -> JsResult<CanvasRenderingContext2d> {
    let settings = options(&[(key, &JsValue::from_bool(value))])?;
    canvas
        .get_context_with_context_options("2d", &settings)?
        .ok_or_else(|| JsValue::from_str("Canvas 2D unavailable"))?
        .dyn_into()
        .map_err(Into::into)
}

struct ScratchCanvas(HtmlCanvasElement);

impl ScratchCanvas {
    fn new(width: u32, height: u32) -> JsResult<Self> {
        let canvas = canvas()?;
        canvas.set_width(width);
        canvas.set_height(height);
        Ok(Self(canvas))
    }
}

impl Drop for ScratchCanvas {
    fn drop(&mut self) {
        self.0.set_width(0);
        self.0.set_height(0);
    }
}
