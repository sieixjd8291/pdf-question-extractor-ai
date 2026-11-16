//! Pure-Rust Leptos 0.7 Question Extractor Gallery, `QuestionCard`, `BoundingBoxEditor`,
//! and `FullscreenModal` (`QuestionCard.tsx`, `BoundingBoxEditor.tsx`, `FullscreenModal.tsx` ports).

use crate::components::modal::{ConfirmDialog, Modal};
use crate::components::toast::use_toast;
use crate::icons::{Icon, IconKind};
use crate::pdf_interop::{
    auto_orient_image_bytes, build_questions_zip_bytes, crop_question_from_page_bytes,
    decode_data_url_bytes, download_bytes, download_data_url, format_question_filename,
    rotate_box_2d, rotate_data_url_90,
};
use crate::storage::next_uid;
use leptos::prelude::*;
use pdf_studio_core::types::{
    ExportFormat, ExtractionSettings, NamingScheme, PageData, QuestionDetection,
};
use std::collections::HashSet;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

fn download_single_question(q: &QuestionDetection, fmt: ExportFormat, scheme: NamingScheme) -> Result<(), String> {
    let fname = format_question_filename(q, fmt, scheme);
    match fmt {
        ExportFormat::Png => {
            let url = q
                .png_data_url
                .as_deref()
                .or(q.jpg_data_url.as_deref())
                .ok_or_else(|| "Question image unavailable.".to_string())?;
            download_data_url(url, &fname)
        }
        ExportFormat::Jpg => {
            let url = q
                .jpg_data_url
                .as_deref()
                .or(q.png_data_url.as_deref())
                .ok_or_else(|| "Question image unavailable.".to_string())?;
            download_data_url(url, &fname)
        }
        ExportFormat::Pdf => {
            if let Some(ref pdf_url) = q.pdf_data_url {
                return download_data_url(pdf_url, &fname);
            }
            let zip_bytes = build_questions_zip_bytes(std::slice::from_ref(q), "pdf", scheme);
            download_bytes(&zip_bytes, "application/zip", &format!("{fname}.zip"))
        }
    }
}

#[component]
fn FullscreenModal(
    question: QuestionDetection,
    format: ExportFormat,
    naming_scheme: NamingScheme,
    on_close: Callback<()>,
) -> impl IntoView {
    let toast = use_toast();
    let preview = question
        .png_data_url
        .clone()
        .or_else(|| question.jpg_data_url.clone());
    let eyebrow = format!("PAGE {}", question.page_number);
    let title = if question.question_number_raw.is_empty() {
        format!("Question {}", question.question_index)
    } else {
        question.question_number_raw.clone()
    };
    let fmt_upper = match format {
        ExportFormat::Png => "PNG",
        ExportFormat::Jpg => "JPG",
        ExportFormat::Pdf => "PDF",
    };
    let q_dl = question.clone();
    let w_px = question.crop_width.unwrap_or(0);
    let h_px = question.crop_height.unwrap_or(0);
    let q_idx = question.question_index;

    view! {
        <Modal
            eyebrow=eyebrow
            title=title
            close_label="Close preview"
            on_close=on_close
            width="lg"
            body_class="preview-canvas"
            header_actions=Box::new(move || {
                let q_click = q_dl.clone();
                view! {
                    <button
                        type="button"
                        class="btn primary btn-sm"
                        on:click=move |_| {
                            if let Err(e) = download_single_question(&q_click, format, naming_scheme) {
                                toast.error(e);
                            }
                        }
                    >
                        <Icon kind=IconKind::Download size=15 />
                        {fmt_upper}
                    </button>
                }.into_any()
            })
            footer=Box::new(move || view! {
                <span>{format!("{w_px} × {h_px} pixels")}</span>
                <span>"Review the crop before exporting"</span>
            }.into_any())
        >
            {match preview {
                Some(src) => view! { <img src=src alt=format!("Question {q_idx}") /> }.into_any(),
                None => view! { <p>"Preview unavailable"</p> }.into_any(),
            }}
        </Modal>
    }
}

#[component]
fn BoundingBoxEditor(
    initial_question: QuestionDetection,
    pages: RwSignal<Vec<PageData>>,
    questions: RwSignal<Vec<QuestionDetection>>,
    on_close: Callback<()>,
) -> impl IntoView {
    let toast = use_toast();
    let current_page_idx = RwSignal::new(initial_question.page_index);
    let selected_q_id = RwSignal::new(Some(initial_question.id.clone()));
    let box_2d = RwSignal::new(initial_question.box_2d);
    let is_drawing_new = RwSignal::new(false);
    let draw_start = RwSignal::new(Option::<(f64, f64)>::None);
    let drag_origin = RwSignal::new(Option::<(f64, f64, [i32; 4])>::None);
    let preview_crop = RwSignal::new(
        initial_question
            .png_data_url
            .clone()
            .or(initial_question.jpg_data_url.clone()),
    );
    let confirm_delete = RwSignal::new(false);
    let is_analyzing_orient = RwSignal::new(false);
    let img_ref = NodeRef::<leptos::html::Img>::new();

    // Recompute live crop whenever box_2d or active page changes
    Effect::new(move |_| {
        let b = box_2d.get();
        let pidx = current_page_idx.get();
        let page_opt = pages.get().get(pidx).cloned();
        if let Some(p) = page_opt {
            if let Ok(bytes) = decode_data_url_bytes(&p.canvas_data_url) {
                if let Ok(cropped) = crop_question_from_page_bytes(&bytes, b) {
                    preview_crop.set(Some(cropped.png_data_url));
                }
            }
        }
    });

    let pointer_to_coords = move |client_x: f64, client_y: f64| -> Option<(f64, f64)> {
        let img = img_ref.get()?;
        let el: &web_sys::Element = &img;
        let rect = el.get_bounding_client_rect();
        if rect.width() <= 1.0 || rect.height() <= 1.0 {
            return None;
        }
        let x = (((client_x - rect.left()) / rect.width()) * 1000.0).clamp(0.0, 1000.0);
        let y = (((client_y - rect.top()) / rect.height()) * 1000.0).clamp(0.0, 1000.0);
        Some((x, y))
    };

    let rotate_current_page = move |cw_deg: u16| {
        let pidx = current_page_idx.get_untracked();
        let Some(page) = pages.get_untracked().get(pidx).cloned() else {
            return;
        };
        let Ok((new_url, nw, nh)) = rotate_data_url_90(&page.canvas_data_url, cw_deg) else {
            toast.error("Could not rotate page image.");
            return;
        };
        let Ok(new_bytes) = decode_data_url_bytes(&new_url) else {
            return;
        };
        let next_active_box = rotate_box_2d(box_2d.get_untracked(), cw_deg);
        box_2d.set(next_active_box);

        let mut updated_ids: Vec<(String, QuestionDetection)> = Vec::new();
        let next_page_qs: Vec<QuestionDetection> = page
            .questions
            .iter()
            .map(|q| {
                let nb = rotate_box_2d(q.box_2d, cw_deg);
                let mut nq = q.clone();
                nq.box_2d = nb;
                if let Ok(c) = crop_question_from_page_bytes(&new_bytes, nb) {
                    nq.png_data_url = Some(c.png_data_url);
                    nq.jpg_data_url = Some(c.jpg_data_url);
                    nq.pdf_data_url = Some(c.pdf_data_url);
                    nq.crop_width = Some(c.width);
                    nq.crop_height = Some(c.height);
                }
                updated_ids.push((nq.id.clone(), nq.clone()));
                nq
            })
            .collect();

        pages.update(|list| {
            if let Some(slot) = list.get_mut(pidx) {
                slot.canvas_data_url = new_url;
                slot.width = nw;
                slot.height = nh;
                slot.questions = next_page_qs;
            }
        });
        questions.update(|all| {
            for q in all.iter_mut() {
                if let Some((_, replacement)) = updated_ids.iter().find(|(id, _)| id == &q.id) {
                    *q = replacement.clone();
                }
            }
        });
    };

    let handle_auto_orient = move |_| {
        if is_analyzing_orient.get_untracked() {
            return;
        }
        let pidx = current_page_idx.get_untracked();
        let Some(page) = pages.get_untracked().get(pidx).cloned() else {
            return;
        };
        is_analyzing_orient.set(true);
        if let Ok(bytes) = decode_data_url_bytes(&page.canvas_data_url) {
            let (_corrected, _w, _h, angle, reason) = auto_orient_image_bytes(&bytes);
            if angle != 0 {
                rotate_current_page(angle);
                toast.success(reason);
            } else {
                toast.success(reason);
            }
        }
        is_analyzing_orient.set(false);
    };

    let handle_save = move |_| {
        let Some(qid) = selected_q_id.get_untracked() else {
            return;
        };
        let pidx = current_page_idx.get_untracked();
        let b = box_2d.get_untracked();
        let Some(page) = pages.get_untracked().get(pidx).cloned() else {
            return;
        };
        let Ok(page_bytes) = decode_data_url_bytes(&page.canvas_data_url) else {
            return;
        };
        let Ok(cropped) = crop_question_from_page_bytes(&page_bytes, b) else {
            toast.error("Failed to crop updated selection.");
            return;
        };

        questions.update(|all| {
            if let Some(q) = all.iter_mut().find(|q| q.id == qid) {
                q.box_2d = b;
                q.png_data_url = Some(cropped.png_data_url.clone());
                q.jpg_data_url = Some(cropped.jpg_data_url.clone());
                q.pdf_data_url = Some(cropped.pdf_data_url.clone());
                q.crop_width = Some(cropped.width);
                q.crop_height = Some(cropped.height);
            }
        });
        pages.update(|list| {
            if let Some(p) = list.get_mut(pidx) {
                if let Some(q) = p.questions.iter_mut().find(|q| q.id == qid) {
                    q.box_2d = b;
                    q.png_data_url = Some(cropped.png_data_url);
                    q.jpg_data_url = Some(cropped.jpg_data_url);
                    q.pdf_data_url = Some(cropped.pdf_data_url);
                    q.crop_width = Some(cropped.width);
                    q.crop_height = Some(cropped.height);
                }
            }
        });
        on_close.run(());
    };

    let update_slider = move |coord_idx: usize, val: i32| {
        box_2d.update(|b| {
            b[coord_idx] = val.clamp(0, 1000);
            if coord_idx == 0 && b[0] >= b[2] {
                b[0] = (b[2] - 10).max(0);
            }
            if coord_idx == 1 && b[1] >= b[3] {
                b[1] = (b[3] - 10).max(0);
            }
            if coord_idx == 2 && b[2] <= b[0] {
                b[2] = (b[0] + 10).min(1000);
            }
            if coord_idx == 3 && b[3] <= b[1] {
                b[3] = (b[1] + 10).min(1000);
            }
        });
    };

    view! {
        <>
            <Modal
                title="Adjust crop"
                eyebrow="BOUNDING BOX EDITOR"
                close_label="Close crop editor"
                on_close=on_close
                width="full"
                class_name="bounding-box-editor"
                body_class="editor-body"
                header_actions=Box::new(move || view! {
                    <div class="flex items-center gap-1.5 flex-wrap">
                        <button
                            type="button"
                            class="btn quiet btn-sm"
                            title="Rotate 90° counter-clockwise"
                            aria-label="Rotate counter-clockwise"
                            on:click=move |_| rotate_current_page(270)
                        >
                            <Icon kind=IconKind::RotateCcw size=14 />
                        </button>
                        <button
                            type="button"
                            class="btn quiet btn-sm"
                            title="Rotate 90° clockwise"
                            aria-label="Rotate clockwise"
                            on:click=move |_| rotate_current_page(90)
                        >
                            <Icon kind=IconKind::RotateCw size=14 />
                        </button>
                        <button
                            type="button"
                            class="btn primary btn-sm font-semibold auto-orient-btn-prominent shadow-sm"
                            disabled=move || is_analyzing_orient.get()
                            on:click=handle_auto_orient
                        >
                            <Icon
                                kind=if is_analyzing_orient.get() { IconKind::Loader2 } else { IconKind::Compass }
                                size=13
                                class=if is_analyzing_orient.get() { "spinner" } else { "" }
                            />
                            <span>"Auto-Correct Orientation"</span>
                        </button>
                        <button
                            type="button"
                            class="icon-button bordered"
                            aria-label="Previous page"
                            disabled=move || current_page_idx.get() == 0
                            on:click=move |_| current_page_idx.update(|i| *i = i.saturating_sub(1))
                        >
                            <Icon kind=IconKind::ChevronLeft size=15 />
                        </button>
                        <span class="chip">
                            {move || format!("{} / {}", current_page_idx.get() + 1, pages.get().len().max(1))}
                        </span>
                        <button
                            type="button"
                            class="icon-button bordered"
                            aria-label="Next page"
                            disabled={move || current_page_idx.get() + 1 >= pages.get().len()}
                            on:click=move |_| {
                                let max_i = pages.get_untracked().len().saturating_sub(1);
                                current_page_idx.update(|i| *i = (*i + 1).min(max_i));
                            }
                        >
                            <Icon kind=IconKind::ChevronRight size=15 />
                        </button>
                    </div>
                }.into_any())
                footer=Box::new(move || view! {
                    <span class="editor-footer-hint">
                        {move || if is_drawing_new.get() {
                            "Drag on the page to draw the new box…"
                        } else if drag_origin.get().is_some() {
                            "Release to drop the box in place…"
                        } else {
                            "Tap a box to edit or drag it, or draw a new one."
                        }}
                    </span>
                    <div class="flex items-center gap-1.5 flex-wrap">
                        <button
                            type="button"
                            class=move || if is_drawing_new.get() { "btn danger" } else { "btn bordered" }
                            on:click=move |_| {
                                is_drawing_new.update(|v| *v = !*v);
                                draw_start.set(None);
                            }
                        >
                            <Icon
                                kind=if is_drawing_new.get() { IconKind::X } else { IconKind::SquareDashed }
                                size=14
                            />
                            {move || if is_drawing_new.get() { "Cancel draw" } else { "Draw new box" }}
                        </button>
                        {move || selected_q_id.get().is_some().then(|| view! {
                            <button type="button" class="btn danger" on:click=move |_| confirm_delete.set(true)>
                                <Icon kind=IconKind::Trash2 size=14 />
                                <span class="hide-sm">"Delete box"</span>
                            </button>
                        })}
                        <button
                            type="button"
                            class="btn primary"
                            disabled=move || selected_q_id.get().is_none()
                            on:click=handle_save
                        >
                            <Icon kind=IconKind::Save size=14 />
                            <span class="hide-sm">"Save & apply crop"</span>
                            <span class="show-sm">"Save"</span>
                        </button>
                    </div>
                }.into_any())
            >
                <div
                    class=move || if is_drawing_new.get() { "editor-canvas select-none drawing" } else { "editor-canvas select-none" }
                    on:pointerdown=move |ev: web_sys::PointerEvent| {
                        if !is_drawing_new.get_untracked() {
                            return;
                        }
                        if let Some((x, y)) = pointer_to_coords(ev.client_x() as f64, ev.client_y() as f64) {
                            draw_start.set(Some((x, y)));
                            let rx = x.round() as i32;
                            let ry = y.round() as i32;
                            box_2d.set([ry, rx, ry, rx]);
                        }
                    }
                    on:pointermove=move |ev: web_sys::PointerEvent| {
                        if is_drawing_new.get_untracked() {
                            if let (Some((sx, sy)), Some((cx, cy))) =
                                (draw_start.get_untracked(), pointer_to_coords(ev.client_x() as f64, ev.client_y() as f64))
                            {
                                box_2d.set([
                                    sy.min(cy).round() as i32,
                                    sx.min(cx).round() as i32,
                                    sy.max(cy).round() as i32,
                                    sx.max(cx).round() as i32,
                                ]);
                            }
                        } else if let Some((ox, oy, ob)) = drag_origin.get_untracked() {
                            if let Some((cx, cy)) = pointer_to_coords(ev.client_x() as f64, ev.client_y() as f64) {
                                let dx = (cx - ox).round() as i32;
                                let dy = (cy - oy).round() as i32;
                                let w = ob[3] - ob[1];
                                let h = ob[2] - ob[0];
                                let nxmin = (ob[1] + dx).clamp(0, 1000 - w);
                                let nymin = (ob[0] + dy).clamp(0, 1000 - h);
                                box_2d.set([nymin, nxmin, nymin + h, nxmin + w]);
                            }
                        }
                    }
                    on:pointerup=move |_| {
                        if is_drawing_new.get_untracked() && draw_start.get_untracked().is_some() {
                            is_drawing_new.set(false);
                            draw_start.set(None);
                            let b = box_2d.get_untracked();
                            if b[2] - b[0] > 8 && b[3] - b[1] > 8 {
                                let pidx = current_page_idx.get_untracked();
                                if let Some(page) = pages.get_untracked().get(pidx).cloned() {
                                    if let Ok(bytes) = decode_data_url_bytes(&page.canvas_data_url) {
                                        if let Ok(cropped) = crop_question_from_page_bytes(&bytes, b) {
                                            let next_idx = (questions.get_untracked().len() as u32) + 1;
                                            let new_id = next_uid("q_custom");
                                            let new_q = QuestionDetection {
                                                id: new_id.clone(),
                                                page_index: pidx,
                                                page_number: (pidx as u32) + 1,
                                                question_index: next_idx,
                                                question_number_raw: format!("Q{next_idx}"),
                                                title_summary: format!("Manual Question {next_idx}"),
                                                box_2d: b,
                                                has_diagram: false,
                                                diagram_types: None,
                                                confidence: 1.0,
                                                sub_parts: None,
                                                is_continuation_from_prev_page: None,
                                                continues_to_next_page: None,
                                                warnings: None,
                                                png_data_url: Some(cropped.png_data_url),
                                                jpg_data_url: Some(cropped.jpg_data_url),
                                                pdf_data_url: Some(cropped.pdf_data_url),
                                                crop_width: Some(cropped.width),
                                                crop_height: Some(cropped.height),
                                                validation: None,
                                            };
                                            questions.update(|all| all.push(new_q.clone()));
                                            pages.update(|list| {
                                                if let Some(slot) = list.get_mut(pidx) {
                                                    slot.questions.push(new_q);
                                                }
                                            });
                                            selected_q_id.set(Some(new_id));
                                        }
                                    }
                                }
                            }
                        }
                        drag_origin.set(None);
                    }
                >
                    <div class="page-frame">
                        <img
                            node_ref=img_ref
                            src=move || pages.get().get(current_page_idx.get()).map(|p| p.canvas_data_url.clone()).unwrap_or_default()
                            alt=move || format!("Page {}", current_page_idx.get() + 1)
                            class="pointer-events-none"
                        />
                        {move || {
                            let pidx = current_page_idx.get();
                            let pqs = pages.get().get(pidx).map(|p| p.questions.clone()).unwrap_or_default();
                            pqs.into_iter().map(|q| {
                                let qid = q.id.clone();
                                let qid_click = q.id.clone();
                                let q_box = q.box_2d;
                                let is_sel = selected_q_id.get().as_deref() == Some(qid.as_str());
                                let [ymin, xmin, ymax, xmax] = if is_sel { box_2d.get() } else { q_box };
                                let label = if q.question_number_raw.is_empty() {
                                    format!("Q{}", q.question_index)
                                } else {
                                    q.question_number_raw.clone()
                                };
                                view! {
                                    <div
                                        style=format!(
                                            "top: {:.2}%; left: {:.2}%; height: {:.2}%; width: {:.2}%;",
                                            (ymin as f64) / 10.0,
                                            (xmin as f64) / 10.0,
                                            ((ymax - ymin).max(1) as f64) / 10.0,
                                            ((xmax - xmin).max(1) as f64) / 10.0,
                                        )
                                        class=if is_sel {
                                            "q-box absolute cursor-pointer transition-all duration-150 border-2 border-accent bg-accent-soft z-20"
                                        } else {
                                            "q-box absolute cursor-pointer transition-all duration-150 border-2 border-positive bg-positive/10 hover:bg-positive/20 z-10"
                                        }
                                        on:pointerdown=move |ev: web_sys::PointerEvent| {
                                            if is_drawing_new.get_untracked() {
                                                return;
                                            }
                                            ev.stop_propagation();
                                            selected_q_id.set(Some(qid.clone()));
                                            box_2d.set(q_box);
                                            if let Some((px, py)) = pointer_to_coords(ev.client_x() as f64, ev.client_y() as f64) {
                                                drag_origin.set(Some((px, py, q_box)));
                                            }
                                        }
                                        on:click=move |ev| {
                                            ev.stop_propagation();
                                            selected_q_id.set(Some(qid_click.clone()));
                                            box_2d.set(q_box);
                                        }
                                    >
                                        <span
                                            class="box-label"
                                            style=if is_sel {
                                                "background: var(--accent-solid); color: #fff;"
                                            } else {
                                                "background: var(--surface); color: var(--positive); border: 1px solid var(--positive-soft);"
                                            }
                                        >
                                            {label}
                                        </span>
                                    </div>
                                }
                            }).collect_view()
                        }}
                    </div>
                </div>

                <aside class="editor-rail">
                    <div class="space-y-2">
                        <div class="rail-block-heading">
                            <span>"Live cropped preview"</span>
                            <span class="chip">
                                {move || {
                                    let b = box_2d.get();
                                    format!("{} × {}", b[3] - b[1], b[2] - b[0])
                                }}
                            </span>
                        </div>
                        <div class="crop-preview">
                            {move || match preview_crop.get() {
                                Some(src) => view! { <img src=src alt="Live crop preview" /> }.into_any(),
                                None => view! { <span class="text-[12.5px] text-secondary">"Generating crop…"</span> }.into_any(),
                            }}
                        </div>
                    </div>

                    <div class="space-y-3">
                        <div class="rail-block-heading">
                            <Icon kind=IconKind::Sliders size=13 />
                            <span>"Boundaries (0–1000)"</span>
                        </div>
                        {[
                            (0usize, "Top (Y-min)"),
                            (2usize, "Bottom (Y-max)"),
                            (1usize, "Left (X-min)"),
                            (3usize, "Right (X-max)"),
                        ]
                        .into_iter()
                        .map(|(idx, label)| {
                            view! {
                                <div class="range-row">
                                    <div class="range-values">
                                        <span>{move || format!("{label}: {}", box_2d.get()[idx])}</span>
                                        <span>{move || format!("{:.1}%", (box_2d.get()[idx] as f64) / 10.0)}</span>
                                    </div>
                                    <input
                                        type="range"
                                        min="0"
                                        max="1000"
                                        aria-label=label
                                        prop:value=move || box_2d.get()[idx].to_string()
                                        on:input=move |ev| {
                                            if let Ok(v) = event_target_value(&ev).parse::<i32>() {
                                                update_slider(idx, v);
                                            }
                                        }
                                    />
                                </div>
                            }
                        })
                        .collect_view()}
                    </div>
                </aside>
            </Modal>

            {move || confirm_delete.get().then(|| view! {
                <ConfirmDialog
                    title="Delete this question block?"
                    message="The crop and its exports will be removed from your results."
                    confirm_label="Delete box"
                    danger=true
                    on_confirm=Callback::new(move |_| {
                        if let Some(qid) = selected_q_id.get_untracked() {
                            questions.update(|all| {
                                all.retain(|q| q.id != qid);
                                for (i, q) in all.iter_mut().enumerate() {
                                    q.question_index = (i as u32) + 1;
                                }
                            });
                            pages.update(|list| {
                                for p in list.iter_mut() {
                                    p.questions.retain(|q| q.id != qid);
                                }
                            });
                            on_close.run(());
                        }
                    })
                    on_close=Callback::new(move |_| confirm_delete.set(false))
                />
            })}
        </>
    }
}

#[component]
fn QuestionCard(
    question: QuestionDetection,
    is_selected: bool,
    naming_scheme: NamingScheme,
    default_format: ExportFormat,
    on_toggle_select: Callback<String>,
    on_edit_box: Callback<QuestionDetection>,
    on_view_fullscreen: Callback<(QuestionDetection, ExportFormat)>,
) -> impl IntoView {
    let toast = use_toast();
    let fmt_sig = RwSignal::new(default_format);
    let copied_msg = RwSignal::new(String::new());

    let q_id = question.id.clone();
    let q_for_preview = question.clone();
    let q_for_edit = question.clone();
    let q_for_dl = question.clone();
    let q_for_title = question.clone();
    let preview_src = question
        .jpg_data_url
        .clone()
        .or_else(|| question.png_data_url.clone());
    let copy_url = question
        .png_data_url
        .clone()
        .or_else(|| question.jpg_data_url.clone());
    let q_idx = question.question_index;
    let q_label = if question.question_number_raw.is_empty() {
        format!("Question {q_idx}")
    } else {
        question.question_number_raw.clone()
    };
    let summary = if question.title_summary.is_empty() {
        "Extracted question".to_string()
    } else {
        question.title_summary.clone()
    };
    let dims_text = format!(
        "{} × {} px{}",
        question.crop_width.unwrap_or(0),
        question.crop_height.unwrap_or(0),
        if question.has_diagram { " · Diagram detected" } else { "" }
    );
    let warnings = question.warnings.clone().unwrap_or_default();

    view! {
        <article
            class=if is_selected { "question-card selected" } else { "question-card" }
            id=format!("question-card-{q_idx}")
        >
            <header>
                <label>
                    <input
                        type="checkbox"
                        checked=is_selected
                        aria-label=format!("Select question {q_idx}")
                        on:change=move |_| on_toggle_select.run(q_id.clone())
                    />
                    <strong>{q_label}</strong>
                </label>
                <span class="chip">{format!("Page {}", question.page_number)}</span>
            </header>

            <button
                type="button"
                class="question-preview"
                aria-label=format!("Preview question {q_idx}")
                on:click=move |_| on_view_fullscreen.run((q_for_preview.clone(), fmt_sig.get()))
            >
                {match preview_src {
                    Some(src) => view! {
                        <img
                            src=src
                            alt=format!("Extracted question {q_idx}")
                            loading="lazy"
                            decoding="async"
                        />
                    }.into_any(),
                    None => view! { <Icon kind=IconKind::Image size=28 /> }.into_any(),
                }}
                <span><Icon kind=IconKind::Maximize2 size=13 />"Preview"</span>
            </button>

            <div class="question-details">
                <p>{summary}</p>
                <small>{dims_text}</small>
            </div>

            <div class="question-actions">
                <button
                    type="button"
                    class="btn quiet btn-sm"
                    on:click=move |_| on_edit_box.run(q_for_edit.clone())
                >
                    <Icon kind=IconKind::Scissors size=14 />
                    "Adjust crop"
                </button>
                <button
                    type="button"
                    class="icon-button"
                    aria-label="Copy question image"
                    on:click=move |_| {
                        if let Some(ref url) = copy_url {
                            let url = url.clone();
                            wasm_bindgen_futures::spawn_local(async move {
                                match crate::pdf_interop::copy_image_data_url_to_clipboard(&url).await {
                                    Ok(()) => copied_msg.set("Copied image to clipboard.".to_string()),
                                    Err(_) => copied_msg.set("Use Download for crisp lossless image.".to_string()),
                                }
                                if let Some(win) = web_sys::window() {
                                    let cb = Closure::once(move || copied_msg.set(String::new()));
                                    let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                                        cb.as_ref().unchecked_ref(),
                                        2600,
                                    );
                                    cb.forget();
                                }
                            });
                        } else {
                            copied_msg.set("Copy unavailable.".to_string());
                            if let Some(win) = web_sys::window() {
                                let cb = Closure::once(move || copied_msg.set(String::new()));
                                let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                                    cb.as_ref().unchecked_ref(),
                                    2600,
                                );
                                cb.forget();
                            }
                        }
                    }
                >
                    <Icon
                        kind=if !copied_msg.get().is_empty() { IconKind::Check } else { IconKind::Copy }
                        size=16
                    />
                </button>
            </div>

            {move || {
                let m = copied_msg.get();
                (!m.is_empty()).then(|| view! { <p class="copy-status" role="status">{m}</p> })
            }}

            {(!warnings.is_empty()).then(|| view! {
                <details class="question-warnings">
                    <summary>{format!("Review notes ({})", warnings.len())}</summary>
                    <ul>
                        {warnings.into_iter().map(|w| view! { <li>{w}</li> }).collect_view()}
                    </ul>
                </details>
            })}

            <footer>
                <select
                    aria-label=format!("Export format for question {q_idx}")
                    prop:value=move || match fmt_sig.get() {
                        ExportFormat::Png => "png",
                        ExportFormat::Pdf => "pdf",
                        ExportFormat::Jpg => "jpg",
                    }
                    on:change=move |ev| {
                        let f = match event_target_value(&ev).as_str() {
                            "png" => ExportFormat::Png,
                            "pdf" => ExportFormat::Pdf,
                            _ => ExportFormat::Jpg,
                        };
                        fmt_sig.set(f);
                    }
                >
                    <option value="jpg">"JPG"</option>
                    <option value="png">"PNG"</option>
                    <option value="pdf">"PDF"</option>
                </select>
                <button
                    type="button"
                    class="btn primary btn-sm"
                    title=move || format_question_filename(&q_for_title, fmt_sig.get(), naming_scheme)
                    on:click=move |_| {
                        if let Err(e) = download_single_question(&q_for_dl, fmt_sig.get(), naming_scheme) {
                            toast.error(e);
                        }
                    }
                >
                    <Icon kind=IconKind::Download size=14 />
                    "Download"
                </button>
            </footer>
        </article>
    }
}

#[component]
pub fn QuestionExtractorView(
    questions: RwSignal<Vec<QuestionDetection>>,
    pages: RwSignal<Vec<PageData>>,
    settings: RwSignal<ExtractionSettings>,
) -> impl IntoView {
    let toast = use_toast();
    let search_query = RwSignal::new(String::new());
    let filter_page = RwSignal::new(0u32); // 0 = all
    let filter_only_diagrams = RwSignal::new(false);
    let selected_ids = RwSignal::new(HashSet::<String>::new());
    let zip_format = RwSignal::new("jpg"); // "jpg" | "png" | "pdf" | "all"
    let editing_question = RwSignal::new(Option::<QuestionDetection>::None);
    let fullscreen_state = RwSignal::new(Option::<(QuestionDetection, ExportFormat)>::None);

    let total_pages = Signal::derive(move || pages.get().len() as u32);

    let filtered_questions = Signal::derive(move || {
        let q_str = search_query.get().trim().to_ascii_lowercase();
        let fp = filter_page.get();
        let diag_only = filter_only_diagrams.get();
        questions
            .get()
            .into_iter()
            .filter(|q| {
                if fp != 0 && q.page_number != fp {
                    return false;
                }
                if diag_only && !q.has_diagram {
                    return false;
                }
                if !q_str.is_empty()
                    && !q.title_summary.to_ascii_lowercase().contains(&q_str)
                    && !q.question_number_raw.to_ascii_lowercase().contains(&q_str)
                {
                    return false;
                }
                true
            })
            .collect::<Vec<_>>()
    });

    let export_zip = move |subset: Option<Vec<QuestionDetection>>, fmt_override: Option<&str>| {
        let list = subset.clone().unwrap_or_else(|| questions.get_untracked());
        if list.is_empty() {
            return;
        }
        let fmt = fmt_override.unwrap_or_else(|| zip_format.get_untracked());
        let scheme = settings
            .get_untracked()
            .naming_scheme
            .unwrap_or(NamingScheme::Index);
        let zip_bytes = build_questions_zip_bytes(&list, fmt, scheme);
        let suffix = if fmt == "all" { "all_formats" } else { fmt };
        let fname = if subset.is_some() {
            format!("questions_selected_{}_{}.zip", list.len(), suffix)
        } else {
            format!("questions_extracted_{suffix}.zip")
        };
        match download_bytes(&zip_bytes, "application/zip", &fname) {
            Ok(()) => toast.success(format!(
                "{} questions exported as {} ZIP.",
                list.len(),
                suffix.to_uppercase()
            )),
            Err(e) => toast.error(format!("Failed to generate ZIP archive: {e}")),
        }
    };

    view! {
        <div class="question-results animate-fadeIn">
            <div class="gallery-toolbar">
                <div class="field-group">
                    <div class="search-field">
                        <Icon kind=IconKind::Search size=15 />
                        <input
                            type="text"
                            aria-label="Search questions"
                            placeholder="Search questions…"
                            prop:value=move || search_query.get()
                            on:input=move |ev| search_query.set(event_target_value(&ev))
                        />
                    </div>

                    {move || (total_pages.get() > 1).then(|| view! {
                        <select
                            aria-label="Filter questions by page"
                            prop:value=move || filter_page.get().to_string()
                            on:change=move |ev| {
                                filter_page.set(event_target_value(&ev).parse::<u32>().unwrap_or(0));
                            }
                        >
                            <option value="0">{move || format!("All pages ({})", total_pages.get())}</option>
                            {(1..=total_pages.get()).map(|p| view! {
                                <option value=p.to_string()>{format!("Page {p}")}</option>
                            }).collect_view()}
                        </select>
                    })}

                    <button
                        type="button"
                        aria-pressed=move || filter_only_diagrams.get().to_string()
                        class=move || if filter_only_diagrams.get() { "chip chip-btn on" } else { "chip chip-btn" }
                        on:click=move |_| filter_only_diagrams.update(|v| *v = !*v)
                    >
                        <Icon kind=IconKind::Sparkles size=13 />
                        <span>
                            {move || format!(
                                "Diagrams ({})",
                                questions.get().iter().filter(|q| q.has_diagram).count()
                            )}
                        </span>
                    </button>
                </div>

                <div class="field-group">
                    {move || {
                        let total_q = questions.get().len();
                        let sel_len = selected_ids.get().len();
                        if sel_len == total_q && total_q > 0 {
                            view! {
                                <button
                                    type="button"
                                    class="btn quiet btn-sm"
                                    on:click=move |_| selected_ids.set(HashSet::new())
                                >
                                    "Deselect all"
                                </button>
                            }.into_any()
                        } else {
                            view! {
                                <button
                                    type="button"
                                    class="btn quiet btn-sm"
                                    on:click=move |_| {
                                        let all: HashSet<String> = questions.get_untracked().into_iter().map(|q| q.id).collect();
                                        selected_ids.set(all);
                                    }
                                >
                                    {format!("Select all ({total_q})")}
                                </button>
                            }.into_any()
                        }
                    }}

                    <div class="segmented" role="group" aria-label="ZIP export format">
                        {["jpg", "png", "pdf", "all"].into_iter().map(|fmt| view! {
                            <button
                                type="button"
                                aria-pressed=move || (zip_format.get() == fmt).to_string()
                                on:click=move |_| zip_format.set(fmt)
                            >
                                {fmt.to_uppercase()}
                            </button>
                        }).collect_view()}
                    </div>

                    <button
                        id="btn-download-zip-toolbar"
                        type="button"
                        class="btn primary"
                        on:click=move |_| export_zip(None, None)
                    >
                        <Icon kind=IconKind::Package size=16 />
                        <span>"Download ZIP"</span>
                    </button>
                </div>
            </div>

            {move || {
                let sel = selected_ids.get();
                (!sel.is_empty()).then(|| {
                    let total_q = questions.get().len();
                    view! {
                        <div class="selection-bar">
                            <span class="chip accent">{format!("{} of {} selected", sel.len(), total_q)}</span>
                            <div class="spacer" />
                            <span class="text-[12.5px] text-secondary hidden sm:inline">"Export selected as"</span>
                            {["pdf", "png", "jpg"].into_iter().map(|fmt| view! {
                                <button
                                    type="button"
                                    class="btn secondary btn-sm"
                                    on:click=move |_| {
                                        let ids = selected_ids.get_untracked();
                                        let subset: Vec<QuestionDetection> = questions
                                            .get_untracked()
                                            .into_iter()
                                            .filter(|q| ids.contains(&q.id))
                                            .collect();
                                        export_zip(Some(subset), Some(fmt));
                                    }
                                >
                                    {fmt.to_uppercase()}
                                </button>
                            }).collect_view()}
                        </div>
                    }
                })
            }}

            {move || {
                let list = filtered_questions.get();
                if list.is_empty() {
                    view! {
                        <div class="empty-results" style="margin: 20px auto;">
                            <Icon kind=IconKind::AlertCircle size=30 />
                            <h2>"No matches"</h2>
                            <p>"No questions match your current search or filter criteria."</p>
                            <button
                                type="button"
                                class="btn secondary"
                                on:click=move |_| {
                                    search_query.set(String::new());
                                    filter_page.set(0);
                                    filter_only_diagrams.set(false);
                                }
                            >
                                "Reset all filters"
                            </button>
                        </div>
                    }.into_any()
                } else {
                    let sel = selected_ids.get();
                    let s = settings.get();
                    let scheme = s.naming_scheme.unwrap_or(NamingScheme::Index);
                    let def_fmt = s.default_export_format.unwrap_or(ExportFormat::Jpg);

                    view! {
                        <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
                            {list.into_iter().map(|q| {
                                let is_sel = sel.contains(&q.id);
                                view! {
                                    <QuestionCard
                                        question=q
                                        is_selected=is_sel
                                        naming_scheme=scheme
                                        default_format=def_fmt
                                        on_toggle_select=Callback::new(move |id: String| {
                                            selected_ids.update(|set| {
                                                if !set.remove(&id) {
                                                    set.insert(id);
                                                }
                                            });
                                        })
                                        on_edit_box=Callback::new(move |target: QuestionDetection| {
                                            editing_question.set(Some(target));
                                        })
                                        on_view_fullscreen=Callback::new(move |pair: (QuestionDetection, ExportFormat)| {
                                            fullscreen_state.set(Some(pair));
                                        })
                                    />
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }
            }}

            {move || editing_question.get().map(|q| view! {
                <BoundingBoxEditor
                    initial_question=q
                    pages=pages
                    questions=questions
                    on_close=Callback::new(move |_| editing_question.set(None))
                />
            })}

            {move || fullscreen_state.get().map(|(q, fmt)| {
                let scheme = settings.get().naming_scheme.unwrap_or(NamingScheme::Index);
                view! {
                    <FullscreenModal
                        question=q
                        format=fmt
                        naming_scheme=scheme
                        on_close=Callback::new(move |_| fullscreen_state.set(None))
                    />
                }
            })}
        </div>
    }
}
