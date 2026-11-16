//! `UploadDropzone` & `ProcessingProgress` components (`UploadDropzone.tsx` & `ProcessingProgress.tsx` 1:1 ports).

use crate::icons::{Icon, IconKind};
use crate::storage::save_settings;
use leptos::prelude::*;
use pdf_studio_core::types::{AppMode, ExtractionSettings, PageData, PageStatus};
use wasm_bindgen::JsCast;

#[component]
pub fn UploadDropzone(
    app_mode: RwSignal<AppMode>,
    settings: RwSignal<ExtractionSettings>,
    is_processing: RwSignal<bool>,
    on_file_upload: Callback<web_sys::File>,
) -> impl IntoView {
    let drag = RwSignal::new(false);
    let drag_depth = RwSignal::new(0i32);
    let error = RwSignal::new(String::new());
    let file_input_ref = NodeRef::<leptos::html::Input>::new();

    let is_book = Signal::derive(move || app_mode.get() == AppMode::BookMapper);

    let accept_files = move |files: Option<web_sys::FileList>| {
        if is_processing.get_untracked() {
            return;
        }
        let Some(list) = files else {
            return;
        };
        if list.length() == 0 {
            return;
        }
        if list.length() != 1 {
            error.set("Choose one document or image at a time.".to_string());
            return;
        }
        let Some(file) = list.get(0) else {
            return;
        };
        let name_lower = file.name().to_ascii_lowercase();
        let ftype = file.type_().to_ascii_lowercase();
        let is_pdf = name_lower.ends_with(".pdf") || ftype == "application/pdf";
        let is_img = ftype.starts_with("image/")
            || name_lower.ends_with(".jpg")
            || name_lower.ends_with(".jpeg")
            || name_lower.ends_with(".png")
            || name_lower.ends_with(".webp")
            || name_lower.ends_with(".bmp");
        if !is_pdf && !is_img {
            error.set("Please choose a .pdf document or image file.".to_string());
            return;
        }
        if file.size() <= 0.0 {
            error.set("This file is empty. Please choose another file.".to_string());
            return;
        }
        error.set(String::new());
        on_file_upload.run(file);
    };

    view! {
        <div class="upload-workspace">
            <section class="welcome">
                <h1>"Upload a PDF"</h1>
                <p>"Turn books into organized chapters or extract questions into ready-to-use files."</p>
            </section>

            <section class="upload-panel" aria-labelledby="upload-heading">
                <div class="panel-heading">
                    <div>
                        <h2 id="upload-heading">
                            {move || if is_book.get() { "Upload your book" } else { "Upload your question paper" }}
                        </h2>
                        <p>
                            {move || if is_book.get() {
                                "Best with bookmarked books or a clear table of contents."
                            } else {
                                "Best with selectable, numbered question text."
                            }}
                        </p>
                    </div>
                    <span>"Add your PDF"</span>
                </div>

                <div
                    id="pdf-dropzone"
                    class=move || {
                        let mut cls = String::from("dropzone");
                        if drag.get() {
                            cls.push_str(" dragging");
                        }
                        if !error.get().is_empty() {
                            cls.push_str(" invalid");
                        }
                        cls
                    }
                    on:dragenter=move |ev| {
                        ev.prevent_default();
                        drag_depth.update(|d| *d += 1);
                        drag.set(true);
                    }
                    on:dragover=move |ev| {
                        ev.prevent_default();
                        if let Some(dt) = ev.data_transfer() {
                            dt.set_drop_effect("copy");
                        }
                    }
                    on:dragleave=move |ev| {
                        ev.prevent_default();
                        drag_depth.update(|d| {
                            *d -= 1;
                            if *d <= 0 {
                                *d = 0;
                                drag.set(false);
                            }
                        });
                    }
                    on:drop=move |ev| {
                        ev.prevent_default();
                        drag_depth.set(0);
                        drag.set(false);
                        accept_files(ev.data_transfer().and_then(|dt| dt.files()));
                    }
                >
                    <span class="upload-icon">
                        <Icon kind=IconKind::Upload size=24 />
                    </span>
                    <h3>
                        {move || if drag.get() {
                            "Drop your document to get started"
                        } else {
                            "Drag and drop your PDF or image here"
                        }}
                    </h3>
                    <p>"or choose a file from your device"</p>
                    <button
                        type="button"
                        class="btn primary"
                        disabled=move || is_processing.get()
                        on:click=move |_| {
                            if let Some(input) = file_input_ref.get() {
                                input.click();
                            }
                        }
                    >
                        <Icon kind=IconKind::Upload size=15 />
                        "Choose File"
                        <Icon kind=IconKind::ArrowRight size=15 />
                    </button>
                    <input
                        node_ref=file_input_ref
                        type="file"
                        accept=".pdf,application/pdf,image/*,.png,.jpg,.jpeg,.webp"
                        aria-label="Choose PDF or image document"
                        hidden=true
                        disabled=move || is_processing.get()
                        on:change=move |ev| {
                            if let Some(target) = ev.target() {
                                if let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>() {
                                    accept_files(input.files());
                                    input.set_value("");
                                }
                            }
                        }
                    />
                    <small>
                        <Icon kind=IconKind::FileText size=13 />
                        "PDF or images · Auto-detects & fixes orientation to 0° upright"
                    </small>
                </div>

                {move || {
                    let msg = error.get();
                    (!msg.is_empty()).then(|| view! {
                        <div class="notice" role="alert">
                            <Icon kind=IconKind::AlertCircle size=17 />
                            <span>{msg}</span>
                        </div>
                    })
                }}

                <div class="upload-options">
                    <span>
                        <Icon kind=IconKind::LockKeyhole size=15 />
                        {move || if is_book.get() {
                            "Initial chapter mapping runs in your browser"
                        } else {
                            "Question detection runs in your browser"
                        }}
                    </span>
                    {move || if !is_book.get() {
                        view! {
                            <label>
                                "Render quality"
                                <select
                                    aria-label="Render quality"
                                    prop:value=move || settings.get().render_scale.to_string()
                                    on:change=move |ev| {
                                        let v = event_target_value(&ev).parse::<u8>().unwrap_or(2);
                                        settings.update(|s| {
                                            s.render_scale = v;
                                            save_settings(s);
                                        });
                                    }
                                >
                                    <option value="2">"Standard · 2×"</option>
                                    <option value="3">"High · 3×"</option>
                                </select>
                            </label>
                        }.into_any()
                    } else {
                        view! { <span>"No sign-up required"</span> }.into_any()
                    }}
                </div>
            </section>

            <section class="steps-line" aria-label="How it works">
                <span><Icon kind=IconKind::Layers size=15 />"Upload a document"</span>
                <Icon kind=IconKind::ArrowRight size=14 />
                <span><Icon kind=IconKind::ScanLine size=15 />"Review the results"</span>
                <Icon kind=IconKind::ArrowRight size=14 />
                <span><Icon kind=IconKind::Download size=15 />"Export what you need"</span>
            </section>

            <footer class="workspace-footer">
                <span>"PDF Studio"</span>
                <span>"Your documents stay on your device."</span>
            </footer>
        </div>
    }
}

#[component]
pub fn ProcessingProgress(
    current_page: RwSignal<u32>,
    total_pages: RwSignal<u32>,
    current_step: RwSignal<String>,
    percent: RwSignal<f64>,
    pages: RwSignal<Vec<PageData>>,
) -> impl IntoView {
    let clamped_pct = Signal::derive(move || {
        let p = percent.get();
        if p.is_finite() {
            p.clamp(0.0, 100.0)
        } else {
            0.0
        }
    });

    view! {
        <section class="processing-card">
            <span class="upload-icon">
                <Icon kind=IconKind::Loader2 size=28 class="spinner" />
            </span>
            <span class="eyebrow">"DOCUMENT IN PROGRESS"</span>
            <h1>"Preparing your document"</h1>
            <p role="status">
                {move || {
                    let s = current_step.get();
                    if s.is_empty() { "Reading your PDF…".to_string() } else { s }
                }}
            </p>
            <div class="progress-meta">
                <span>
                    {move || format!("Page {} of {}", current_page.get(), total_pages.get().max(1))}
                </span>
                <strong>{move || format!("{}%", clamped_pct.get().round() as i32)}</strong>
            </div>
            <div
                class="progress-track"
                role="progressbar"
                aria-label="Document processing"
                aria-valuemin="0"
                aria-valuemax="100"
                aria-valuenow=move || (clamped_pct.get().round() as i32).to_string()
            >
                <span style=move || format!("width: {:.1}%;", clamped_pct.get()) />
            </div>
            {move || {
                let list = pages.get();
                (!list.is_empty()).then(|| {
                    let done = list.iter().filter(|p| p.status == PageStatus::Completed).count();
                    view! {
                        <p class="processing-summary">
                            <Icon kind=IconKind::CheckCircle2 size=17 />
                            {format!("{done} of {} pages analyzed", list.len())}
                        </p>
                    }
                })
            }}
            <div class="processing-tip">
                <Icon kind=IconKind::FileText size=17 />
                <span>"Keep this tab open. Larger documents may take a little longer."</span>
            </div>
        </section>
    }
}
