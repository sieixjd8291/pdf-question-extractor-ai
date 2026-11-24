fn main() {
    pdf_studio_web::mount_wasm_app();
    #[cfg(target_arch = "wasm32")]
    register_offline_worker();
}

#[cfg(target_arch = "wasm32")]
fn register_offline_worker() {
    use wasm_bindgen::{closure::Closure, JsCast, JsValue};
    use wasm_bindgen_futures::{spawn_local, JsFuture};

    let Some(window) = web_sys::window() else { return };
    let hostname = window.location().hostname().unwrap_or_default();
    let navigator = window.navigator();
    if matches!(hostname.as_str(), "localhost" | "127.0.0.1")
        || !js_sys::Reflect::has(&navigator, &JsValue::from_str("serviceWorker")).unwrap_or(false)
    {
        return;
    }
    let register = move || {
        let worker = navigator.service_worker();
        spawn_local(async move {
            let _ = JsFuture::from(worker.register("/sw.js")).await;
        });
    };
    if window.document().is_some_and(|doc| doc.ready_state() == "complete") {
        register();
    } else {
        let callback = Closure::once_into_js(register);
        let options = web_sys::AddEventListenerOptions::new();
        options.set_once(true);
        let _ = window.add_event_listener_with_callback_and_add_event_listener_options(
            "load", callback.unchecked_ref(), &options,
        );
    }
}
