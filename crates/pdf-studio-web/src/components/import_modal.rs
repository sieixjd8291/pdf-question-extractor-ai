//! Pure-Rust Archive (`.zip`, `.tar`, `.tar.gz`, `.tgz`) & Code File Importer Modal (`ImportWorkspaceModal.tsx` port).

use crate::icons::{Icon, IconKind};
use leptos::prelude::*;
use pdf_studio_core::archive_import::{
    analyze_extracted_files, extract_tar_archive_bytes, extract_zip_archive_bytes,
    is_code_or_text_file, ExtractedCodeFile, ImportAnalysis, ImportMode, IntegrationOptions,
};
use pdf_studio_core::workspace::LatexProjectNode;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

fn format_bytes(bytes: usize) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    if bytes < 1024 * 1024 {
        return format!("{:.1} KB", (bytes as f64) / 1024.0);
    }
    format!("{:.1} MB", (bytes as f64) / (1024.0 * 1024.0))
}

pub async fn read_browser_files(file_list: web_sys::FileList) -> Result<(Vec<ExtractedCodeFile>, String), String> {
    let count = file_list.length();
    if count == 0 {
        return Ok((Vec::new(), String::new()));
    }
    if count == 1 {
        if let Some(file) = file_list.get(0) {
            let name = file.name();
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".zip") {
                let buf = JsFuture::from(file.array_buffer())
                    .await
                    .map_err(|_| "Failed to read ZIP file.")?;
                let bytes = js_sys::Uint8Array::new(&buf).to_vec();
                let extracted = extract_zip_archive_bytes(&bytes)?;
                return Ok((extracted, name));
            }
            if lower.ends_with(".tar") || lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
                let buf = JsFuture::from(file.array_buffer())
                    .await
                    .map_err(|_| "Failed to read TAR archive.")?;
                let bytes = js_sys::Uint8Array::new(&buf).to_vec();
                let extracted = extract_tar_archive_bytes(&bytes)?;
                return Ok((extracted, name));
            }
        }
    }

    let mut out = Vec::new();
    let mut first_name = String::new();
    let mut folder_root: Option<String> = None;
    for i in 0..count {
        let Some(file) = file_list.get(i) else {
            continue;
        };
        let fname = file.name();
        if first_name.is_empty() {
            first_name = fname.clone();
        }
        let rel_opt = js_sys::Reflect::get(&file, &wasm_bindgen::JsValue::from_str("webkitRelativePath"))
            .ok()
            .and_then(|v| v.as_string())
            .filter(|s| !s.trim().is_empty());
        if folder_root.is_none() {
            if let Some(ref rp) = rel_opt {
                if let Some((top, _)) = rp.split_once('/') {
                    if !top.trim().is_empty() {
                        folder_root = Some(top.trim().to_string());
                    }
                }
            }
        }
        let rel_path = rel_opt.unwrap_or_else(|| fname.clone());

        let Ok(buf) = JsFuture::from(file.array_buffer()).await else {
            continue;
        };
        let bytes = js_sys::Uint8Array::new(&buf).to_vec();
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        if is_code_or_text_file(&rel_path, Some(&text)) {
            let ext = fname.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            let is_tex = matches!(ext.as_str(), "tex" | "latex" | "ltx");
            let size = text.len();
            out.push(ExtractedCodeFile {
                path: rel_path.clone(),
                name: fname,
                subpath: rel_path,
                content: text,
                size,
                extension: ext,
                is_tex,
                selected: true,
            });
        }
    }
    let source = if let Some(root) = folder_root {
        root
    } else if count == 1 {
        first_name
    } else {
        format!("{count} Files")
    };
    Ok((out, source))
}

#[component]
pub fn ImportWorkspaceModal(
    is_open: RwSignal<bool>,
    active_project: Signal<Option<LatexProjectNode>>,
    on_import: Callback<(Vec<ExtractedCodeFile>, IntegrationOptions)>,
    on_close: Callback<()>,
    #[prop(optional)] initial_files: Option<Signal<Option<(Vec<ExtractedCodeFile>, String)>>>,
) -> impl IntoView {
    let loading = RwSignal::new(false);
    let error_msg = RwSignal::new(Option::<String>::None);
    let source_name = RwSignal::new(String::new());
    let analysis = RwSignal::new(Option::<ImportAnalysis>::None);
    let mode = RwSignal::new(ImportMode::NewProject);
    let project_name = RwSignal::new(String::new());
    let drag_active = RwSignal::new(false);
    let folder_input_ref = NodeRef::<leptos::html::Input>::new();

    Effect::new(move |_| {
        if let Some(el) = folder_input_ref.get() {
            let _ = el.set_attribute("webkitdirectory", "");
            let _ = el.set_attribute("directory", "");
        }
    });

    let apply_extracted = move |files: Vec<ExtractedCodeFile>, src: String| {
        if files.is_empty() {
            error_msg.set(Some(
                "No code or text files found in the selected archive or files.".to_string(),
            ));
            analysis.set(None);
            return;
        }
        error_msg.set(None);
        let a = analyze_extracted_files(files, &src);
        project_name.set(a.suggested_project_name.clone());
        if a.top_level_folders.len() > 1 {
            mode.set(ImportMode::MultiProject);
        } else {
            mode.set(ImportMode::NewProject);
        }
        source_name.set(src);
        analysis.set(Some(a));
    };

    Effect::new(move |_| {
        if !is_open.get() {
            analysis.set(None);
            error_msg.set(None);
            loading.set(false);
            drag_active.set(false);
        } else if let Some(sig) = initial_files {
            if let Some((files, src)) = sig.get() {
                if !files.is_empty() {
                    apply_extracted(files, src);
                }
            }
        }
    });

    let on_file_input = move |ev: web_sys::Event| {
        let Some(target) = ev.target() else { return };
        let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>() else {
            return;
        };
        let Some(files) = input.files() else { return };
        loading.set(true);
        error_msg.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            match read_browser_files(files).await {
                Ok((extracted, src)) => apply_extracted(extracted, src),
                Err(e) => error_msg.set(Some(e)),
            }
            loading.set(false);
            input.set_value("");
        });
    };

    let on_drop = move |ev: web_sys::DragEvent| {
        ev.prevent_default();
        drag_active.set(false);
        let Some(dt) = ev.data_transfer() else { return };
        let Some(files) = dt.files() else { return };
        loading.set(true);
        error_msg.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            match read_browser_files(files).await {
                Ok((extracted, src)) => apply_extracted(extracted, src),
                Err(e) => error_msg.set(Some(e)),
            }
            loading.set(false);
        });
    };

    let confirm_import = move |_| {
        let Some(curr) = analysis.get() else { return };
        let selected: Vec<ExtractedCodeFile> =
            curr.files.into_iter().filter(|f| f.selected).collect();
        if selected.is_empty() {
            return;
        }
        let name = {
            let trimmed = project_name.get().trim().to_string();
            if trimmed.is_empty() {
                curr.suggested_project_name
            } else {
                trimmed
            }
        };
        let opts = IntegrationOptions {
            mode: mode.get(),
            project_name: name,
            target_project_id: active_project.get().map(|p| p.id),
        };
        on_import.run((selected, opts));
        on_close.run(());
    };

    view! {
        {move || {
            if !is_open.get() {
                return None;
            }
            Some(view! {
                <div
                    class="modal-backdrop"
                    style="z-index: 75;"
                    on:click=move |ev| {
                        if ev.target() == ev.current_target() {
                            on_close.run(());
                        }
                    }
                >
                    <div
                        class="modal-panel md import-dialog-panel"
                        role="dialog"
                        aria-modal="true"
                        aria-labelledby="import-title"
                        style="max-width: 640px; width: 92%;"
                        on:click=move |ev| ev.stop_propagation()
                    >
                        <header class="modal-header">
                            <div class="modal-heading" style="display:flex;align-items:center;gap:10px;">
                                <Icon kind=IconKind::FolderArchive size=18 />
                                <div>
                                    <h2 id="import-title" style="margin:0;font-size:16px;font-weight:700;">
                                        "Import Code & Projects"
                                    </h2>
                                    <p style="margin:0;font-size:12px;color:var(--secondary);">
                                        "Integrate ZIP, TAR, TGZ archives, or LaTeX code files (100% pure-Rust WASM parser)"
                                    </p>
                                </div>
                            </div>
                            <button type="button" class="icon-button" aria-label="Close dialog" on:click=move |_| on_close.run(())>
                                <Icon kind=IconKind::X size=16 />
                            </button>
                        </header>

                        <div class="modal-body" style="padding: 16px 20px;">
                            {move || error_msg.get().map(|err| view! {
                                <div class="banner error" style="display:flex;gap:8px;align-items:center;margin-bottom:12px;">
                                    <Icon kind=IconKind::AlertCircle size=16 />
                                    <span style="font-size:13px;">{err}</span>
                                </div>
                            })}

                            {move || {
                                if loading.get() {
                                    view! {
                                        <div style="text-align:center;padding:36px 16px;">
                                            <p style="font-size:14px;font-weight:600;margin:0;">"Unpacking and parsing files in WASM…"</p>
                                        </div>
                                    }.into_any()
                                } else if let Some(curr) = analysis.get() {
                                    let selected_count = curr.files.iter().filter(|f| f.selected).count();
                                    let top_folder_len = curr.top_level_folders.len();
                                    view! {
                                        <div>
                                            <div style="display:flex;align-items:center;justify-content:space-between;padding:10px 14px;background:var(--muted);border-radius:var(--r-md);margin-bottom:14px;border:1px solid var(--line);">
                                                <div style="display:flex;align-items:center;gap:8px;min-width:0;">
                                                    <Icon kind=IconKind::FolderArchive size=16 />
                                                    <strong style="font-size:13px;">{source_name.get()}</strong>
                                                    <span class="chip" style="font-size:11px;">
                                                        {format!("{} code files ({})", curr.total_count, format_bytes(curr.total_size))}
                                                    </span>
                                                </div>
                                                <button
                                                    type="button"
                                                    class="btn quiet btn-sm"
                                                    on:click=move |_| {
                                                        analysis.set(None);
                                                        error_msg.set(None);
                                                    }
                                                >
                                                    "Change file"
                                                </button>
                                            </div>

                                            <div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(160px,1fr));gap:8px;margin-bottom:14px;">
                                                <button
                                                    type="button"
                                                    class=move || if mode.get() == ImportMode::NewProject { "setting-choice selected" } else { "setting-choice" }
                                                    on:click=move |_| mode.set(ImportMode::NewProject)
                                                >
                                                    <strong>"New Project"</strong>
                                                    <span>"Create as a clean project"</span>
                                                </button>
                                                {move || active_project.get().map(|ap| view! {
                                                    <button
                                                        type="button"
                                                        class=move || if mode.get() == ImportMode::IntoActive { "setting-choice selected" } else { "setting-choice" }
                                                        on:click=move |_| mode.set(ImportMode::IntoActive)
                                                    >
                                                        <strong>{format!("Into “{}”", ap.name)}</strong>
                                                        <span>"Add into open project"</span>
                                                    </button>
                                                })}
                                                {(top_folder_len > 1).then(|| view! {
                                                    <button
                                                        type="button"
                                                        class=move || if mode.get() == ImportMode::MultiProject { "setting-choice selected" } else { "setting-choice" }
                                                        on:click=move |_| mode.set(ImportMode::MultiProject)
                                                    >
                                                        <strong>"Folder Hierarchy"</strong>
                                                        <span>{format!("{top_folder_len} projects in a folder")}</span>
                                                    </button>
                                                })}
                                            </div>

                                            {move || (mode.get() != ImportMode::IntoActive).then(|| view! {
                                                <div style="margin-bottom:14px;">
                                                    <label style="font-size:12px;font-weight:600;display:block;margin-bottom:4px;">
                                                        {if mode.get() == ImportMode::MultiProject { "Folder Name" } else { "Project Name" }}
                                                    </label>
                                                    <input
                                                        type="text"
                                                        prop:value=move || project_name.get()
                                                        on:input=move |ev| project_name.set(event_target_value(&ev))
                                                        style="width:100%;"
                                                    />
                                                </div>
                                            })}

                                            <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:6px;font-size:12px;">
                                                <span style="font-weight:600;color:var(--secondary);">
                                                    {format!("{selected_count} of {} selected", curr.files.len())}
                                                </span>
                                                <div style="display:flex;gap:6px;">
                                                    <button
                                                        type="button"
                                                        class="btn quiet btn-sm"
                                                        on:click=move |_| {
                                                            analysis.update(|opt| {
                                                                if let Some(ref mut a) = opt {
                                                                    for item in &mut a.files {
                                                                        item.selected = true;
                                                                    }
                                                                }
                                                            });
                                                        }
                                                    >
                                                        "Select all"
                                                    </button>
                                                    <button
                                                        type="button"
                                                        class="btn quiet btn-sm"
                                                        on:click=move |_| {
                                                            analysis.update(|opt| {
                                                                if let Some(ref mut a) = opt {
                                                                    for item in &mut a.files {
                                                                        item.selected = false;
                                                                    }
                                                                }
                                                            });
                                                        }
                                                    >
                                                        "Deselect all"
                                                    </button>
                                                </div>
                                            </div>

                                            <div style="max-height:200px;overflow-y:auto;border:1px solid var(--line);border-radius:var(--r-sm);padding:6px;margin-bottom:14px;">
                                                {curr.files.iter().map(|f| {
                                                    let f_path = f.path.clone();
                                                    let checked = f.selected;
                                                    let sub = f.subpath.clone();
                                                    let sz = format_bytes(f.size);
                                                    view! {
                                                        <label style="display:flex;align-items:center;justify-content:space-between;padding:4px 8px;font-size:12px;cursor:pointer;">
                                                            <span style="display:flex;align-items:center;gap:8px;">
                                                                <input
                                                                    type="checkbox"
                                                                    prop:checked=checked
                                                                    on:change=move |_| {
                                                                        let target_p = f_path.clone();
                                                                        analysis.update(|opt| {
                                                                            if let Some(ref mut a) = opt {
                                                                                for item in &mut a.files {
                                                                                    if item.path == target_p {
                                                                                        item.selected = !item.selected;
                                                                                    }
                                                                                }
                                                                            }
                                                                        });
                                                                    }
                                                                />
                                                                <span>{sub}</span>
                                                            </span>
                                                            <span style="color:var(--secondary);">{sz}</span>
                                                        </label>
                                                    }
                                                }).collect_view()}
                                            </div>

                                            <div style="display:flex;justify-content:flex-end;gap:8px;">
                                                <button type="button" class="btn quiet" on:click=move |_| on_close.run(())>"Cancel"</button>
                                                <button
                                                    type="button"
                                                    class="btn primary"
                                                    disabled=selected_count == 0
                                                    on:click=confirm_import
                                                >
                                                    {format!("Import {selected_count} file{}", if selected_count == 1 { "" } else { "s" })}
                                                </button>
                                            </div>
                                        </div>
                                    }.into_any()
                                } else {
                                    view! {
                                        <div
                                            on:dragover=move |ev| {
                                                ev.prevent_default();
                                                drag_active.set(true);
                                            }
                                            on:dragleave=move |_| drag_active.set(false)
                                            on:drop=on_drop
                                            style=move || format!(
                                                "border:2px dashed var(--line-strong);border-radius:var(--r-lg);padding:32px 20px;text-align:center;background:{};",
                                                if drag_active.get() { "var(--accent-soft)" } else { "var(--muted)" }
                                            )
                                        >
                                            <div style="width:48px;height:48px;border-radius:50%;background:var(--surface);display:grid;place-items:center;margin:0 auto 12px;color:var(--accent);">
                                                <Icon kind=IconKind::Upload size=22 />
                                            </div>
                                            <h3 style="font-size:15px;font-weight:600;margin:0 0 6px;">
                                                "Drag and drop your archive or code files here"
                                            </h3>
                                            <p style="font-size:12.5px;color:var(--secondary);max-width:440px;margin:0 auto 18px;line-height:1.5;">
                                                "Supports .zip, .tar, .tar.gz, .tgz archives, or .tex, .bib, .sty, and code files."
                                            </p>
                                            <div style="display:flex;gap:10px;justify-content:center;flex-wrap:wrap;">
                                                <label class="btn primary btn-sm" style="cursor:pointer;">
                                                    <Icon kind=IconKind::FolderArchive size=14 />
                                                    <span>"Choose Archive (.zip / .tar.gz)"</span>
                                                    <input
                                                        type="file"
                                                        accept=".zip,.tar,.tar.gz,.tgz,application/zip,application/x-tar,application/gzip"
                                                        hidden
                                                        on:change=on_file_input
                                                    />
                                                </label>
                                                <label class="btn secondary btn-sm" style="cursor:pointer;">
                                                    <Icon kind=IconKind::FolderUp size=14 />
                                                    <span>"Choose Folder"</span>
                                                    <input
                                                        node_ref=folder_input_ref
                                                        type="file"
                                                        multiple
                                                        hidden
                                                        on:change=on_file_input
                                                    />
                                                </label>
                                                <label class="btn secondary btn-sm" style="cursor:pointer;">
                                                    <Icon kind=IconKind::FileUp size=14 />
                                                    <span>"Select Code Files"</span>
                                                    <input
                                                        type="file"
                                                        multiple
                                                        accept=".tex,.latex,.ltx,.bib,.sty,.cls,.txt,.md,.json,.py,.c,.cpp,.h,.rs,.js,.ts"
                                                        hidden
                                                        on:change=on_file_input
                                                    />
                                                </label>
                                            </div>
                                        </div>
                                    }.into_any()
                                }
                            }}
                        </div>
                    </div>
                </div>
            })
        }}
    }
}
