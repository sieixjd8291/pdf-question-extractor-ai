//! Complete 5-tab `SettingsModal` (`SettingsModal.tsx` port).

use crate::components::modal::Modal;
use crate::icons::{Icon, IconKind};
use crate::storage::{
    clear_gemini_api_key, dispatch_window_event, get_gemini_api_key, get_latex_autocompile,
    save_settings, set_gemini_api_key, set_latex_autocompile, validate_gemini_api_key,
};
use crate::theme::{get_stored_theme, set_theme_preference, ThemePreference};
use leptos::prelude::*;
use pdf_studio_core::types::{
    ExportFormat, ExtractionSettings, NamingScheme, ScanMargin, ScanPageSize, ScanQualityPreset,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    ChapterMapper,
    QuestionExtractor,
    LatexStudio,
    CamScanner,
}

#[component]
pub fn SettingsModal(
    settings: RwSignal<ExtractionSettings>,
    #[prop(default = SettingsTab::General)] initial_tab: SettingsTab,
    on_close: Callback<()>,
) -> impl IntoView {
    let tab = RwSignal::new(initial_tab);
    let theme = RwSignal::new(get_stored_theme());
    let api_key_draft = RwSignal::new(get_gemini_api_key());
    let saved_key = RwSignal::new(get_gemini_api_key());
    let reveal_key = RwSignal::new(false);
    let storage_error = RwSignal::new(Option::<String>::None);
    let key_valid = RwSignal::new(false);
    let auto_compile = RwSignal::new(get_latex_autocompile());

    let run_key_check = move |candidate: String| {
        let trimmed = candidate.trim().to_string();
        if trimmed.is_empty() {
            key_valid.set(false);
            return;
        }
        wasm_bindgen_futures::spawn_local(async move {
            let valid = validate_gemini_api_key(&trimmed).await;
            if api_key_draft.get_untracked().trim() == trimmed {
                key_valid.set(valid);
            }
        });
    };

    // Validate stored key on open
    run_key_check(api_key_draft.get_untracked());

    let update_settings = move |mutator: Box<dyn FnOnce(&mut ExtractionSettings)>| {
        settings.update(|s| {
            mutator(s);
            save_settings(s);
        });
    };

    let handle_done = Callback::new(move |_| {
        let draft = api_key_draft.get().trim().to_string();
        if draft != saved_key.get() && !set_gemini_api_key(&draft) {
            storage_error.set(Some(
                "Browser storage is unavailable. The API key could not be saved.".to_string(),
            ));
            return;
        }
        on_close.run(());
    });

    let handle_save_key = move |_| {
        let draft = api_key_draft.get().trim().to_string();
        if !set_gemini_api_key(&draft) {
            storage_error.set(Some(
                "Browser storage is unavailable. The API key could not be saved.".to_string(),
            ));
            return;
        }
        api_key_draft.set(draft.clone());
        saved_key.set(draft.clone());
        storage_error.set(None);
        run_key_check(draft);
    };

    let handle_remove_key = move |_| {
        clear_gemini_api_key();
        api_key_draft.set(String::new());
        saved_key.set(String::new());
        reveal_key.set(false);
        key_valid.set(false);
        storage_error.set(None);
    };

    let tabs = [
        (SettingsTab::General, "General", IconKind::Settings2),
        (SettingsTab::ChapterMapper, "Chapter mapper", IconKind::BookOpen),
        (
            SettingsTab::QuestionExtractor,
            "Question extractor",
            IconKind::Scissors,
        ),
        (SettingsTab::LatexStudio, "LaTeX Studio", IconKind::FileCode2),
        (SettingsTab::CamScanner, "Cam scanner", IconKind::Camera),
    ];

    view! {
        <Modal
            title="Settings"
            title_icon=IconKind::Settings2
            close_label="Close settings"
            on_close=handle_done
            width="md"
            footer=Box::new(move || view! {
                <span>"Changes apply immediately"</span>
                <div>
                    <button type="button" class="btn primary" on:click=move |_| handle_done.run(())>
                        "Done"
                    </button>
                </div>
            }.into_any())
        >
            <div class="settings-tabs" role="tablist" aria-label="Settings sections">
                {tabs.into_iter().map(|(id, label, ic)| view! {
                    <button
                        type="button"
                        role="tab"
                        aria-selected=move || if tab.get() == id { "true" } else { "false" }
                        class=move || if tab.get() == id { "active" } else { "" }
                        on:click=move |_| tab.set(id)
                    >
                        <Icon kind=ic size=14 />
                        <span>{label}</span>
                    </button>
                }).collect_view()}
            </div>

            <div class="settings-body">
                {move || match tab.get() {
                    SettingsTab::General => view! {
                        <div>
                            <fieldset>
                                <legend>
                                    <span class="inline-flex items-center gap-2">
                                        <Icon kind=IconKind::Sparkles size=14 />
                                        "Gemini AI"
                                    </span>
                                </legend>
                                <p>
                                    "Don't have a key? "
                                    <a
                                        href="https://aistudio.google.com/apikey"
                                        target="_blank"
                                        rel="noreferrer noopener"
                                        class="gemini-link"
                                    >
                                        "Get a free API key at Google AI Studio "
                                        <Icon kind=IconKind::ExternalLink size=14 />
                                    </a>
                                </p>
                                <div class="setting-grid" style="grid-template-columns: 1fr;">
                                    <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
                                        <span class=move || if !saved_key.get().is_empty() { "chip accent" } else { "chip" }>
                                            <Icon kind=IconKind::KeyRound size=12 />
                                            " "{move || if !saved_key.get().is_empty() { "API key saved" } else { "No API key" }}
                                        </span>
                                        <span class="chip">"1. gemini-2.5-flash"</span>
                                        <span class="chip">"2. gemini-2.5-pro"</span>
                                        <span class="chip">"3. Multi-provider AI fallback"</span>
                                    </div>
                                    <div style="display:flex;gap:8px;flex-wrap:wrap;">
                                        <input
                                            type=move || if reveal_key.get() { "text" } else { "password" }
                                            prop:value=move || api_key_draft.get()
                                            placeholder="Paste your Gemini API key (AIza…)"
                                            aria-label="Gemini API key"
                                            autocomplete="off"
                                            spellcheck="false"
                                            style="flex: 1 1 220px; min-width: 0;"
                                            on:input=move |ev| {
                                                let v = event_target_value(&ev);
                                                api_key_draft.set(v.clone());
                                                storage_error.set(None);
                                                run_key_check(v);
                                            }
                                        />
                                        <button
                                            type="button"
                                            class="btn quiet"
                                            disabled=move || api_key_draft.get().is_empty()
                                            aria-label=move || if reveal_key.get() { "Hide API key" } else { "Show API key" }
                                            on:click=move |_| reveal_key.update(|v| *v = !*v)
                                        >
                                            {move || view! { <Icon kind=if reveal_key.get() { IconKind::EyeOff } else { IconKind::Eye } size=15 /> }}
                                        </button>
                                        <button
                                            type="button"
                                            class="btn secondary"
                                            disabled=move || api_key_draft.get().trim() == saved_key.get()
                                            on:click=handle_save_key
                                        >
                                            "Save key"
                                        </button>
                                        <button
                                            type="button"
                                            class="btn quiet"
                                            disabled=move || saved_key.get().is_empty() && api_key_draft.get().is_empty()
                                            on:click=handle_remove_key
                                        >
                                            "Remove"
                                        </button>
                                    </div>
                                    <div role="status" aria-live="polite">
                                        {move || (key_valid.get() && storage_error.get().is_none()).then(|| view! {
                                            <p style="display:flex;align-items:center;gap:6px;margin:0;font-size:13px;color:var(--ok, #16a34a);">
                                                <Icon kind=IconKind::CheckCircle2 size=14 />
                                                "Valid API key"
                                            </p>
                                        })}
                                        {move || storage_error.get().map(|err| view! {
                                            <p style="margin:0;font-size:13px;color:var(--danger, #dc2626);">{err}</p>
                                        })}
                                    </div>
                                </div>
                            </fieldset>

                            <fieldset>
                                <legend>"Theme"</legend>
                                <p>"Choose how PDF Studio looks on this device."</p>
                                <div class="setting-grid three">
                                    {[
                                        (ThemePreference::Light, "Light", IconKind::Sun),
                                        (ThemePreference::Dark, "Dark", IconKind::Moon),
                                        (ThemePreference::System, "System", IconKind::Monitor),
                                    ].into_iter().map(|(val, title, ic)| view! {
                                        <button
                                            type="button"
                                            aria-pressed=move || if theme.get() == val { "true" } else { "false" }
                                            class=move || if theme.get() == val { "setting-choice compact selected" } else { "setting-choice compact" }
                                            on:click=move |_| {
                                                set_theme_preference(val);
                                                theme.set(val);
                                            }
                                        >
                                            <span class="inline-flex items-center gap-2">
                                                <Icon kind=ic size=15 />
                                                {title}
                                            </span>
                                        </button>
                                    }).collect_view()}
                                </div>
                            </fieldset>
                        </div>
                    }.into_any(),

                    SettingsTab::ChapterMapper => view! {
                        <div>
                            <fieldset>
                                <legend>"Render quality"</legend>
                                <p>"Higher resolution keeps small text sharp while pages are analysed, but uses more memory."</p>
                                <div class="setting-grid two">
                                    {[
                                        (2u8, "Standard · 2×", "Recommended for most documents"),
                                        (3u8, "High · 3×", "More detail for diagrams and fine text"),
                                    ].into_iter().map(|(scale, title, desc)| view! {
                                        <button
                                            type="button"
                                            aria-pressed=move || if settings.get().render_scale == scale { "true" } else { "false" }
                                            class=move || if settings.get().render_scale == scale { "setting-choice selected" } else { "setting-choice" }
                                            on:click=move |_| update_settings(Box::new(move |s| s.render_scale = scale))
                                        >
                                            <strong>{title}</strong>
                                            <span>{desc}</span>
                                        </button>
                                    }).collect_view()}
                                </div>
                            </fieldset>
                            <div class="settings-note">
                                <Icon kind=IconKind::Info size=16 />
                                <p>"Split chapter PDFs keep their original quality — render quality only affects how pages are processed on your next upload."</p>
                            </div>
                        </div>
                    }.into_any(),

                    SettingsTab::QuestionExtractor => view! {
                        <div>
                            <fieldset>
                                <legend>"Default export format"</legend>
                                <p>"Used for question downloads and ZIP archives."</p>
                                <div class="setting-grid three">
                                    {[
                                        (ExportFormat::Jpg, "JPG"),
                                        (ExportFormat::Png, "PNG"),
                                        (ExportFormat::Pdf, "PDF"),
                                    ].into_iter().map(|(fmt, label)| view! {
                                        <button
                                            type="button"
                                            aria-pressed=move || if settings.get().default_export_format == Some(fmt) { "true" } else { "false" }
                                            class=move || if settings.get().default_export_format == Some(fmt) { "setting-choice compact selected" } else { "setting-choice compact" }
                                            on:click=move |_| update_settings(Box::new(move |s| s.default_export_format = Some(fmt)))
                                        >
                                            {label}
                                        </button>
                                    }).collect_view()}
                                </div>
                            </fieldset>
                            <fieldset>
                                <legend>"File naming"</legend>
                                <p>"Keep your exported questions easy to find."</p>
                                <div class="setting-grid">
                                    {[
                                        (NamingScheme::Index, "Sequential", "question_001.jpg"),
                                        (NamingScheme::Label, "Question label", "Q1_001.jpg"),
                                        (NamingScheme::PageIndex, "Page + question", "page_1_question_001.jpg"),
                                    ].into_iter().map(|(scheme, title, ex)| view! {
                                        <button
                                            type="button"
                                            aria-pressed=move || if settings.get().naming_scheme == Some(scheme) { "true" } else { "false" }
                                            class=move || if settings.get().naming_scheme == Some(scheme) { "setting-choice row selected" } else { "setting-choice row" }
                                            on:click=move |_| update_settings(Box::new(move |s| s.naming_scheme = Some(scheme)))
                                        >
                                            <strong>{title}</strong>
                                            <code>{ex}</code>
                                        </button>
                                    }).collect_view()}
                                </div>
                            </fieldset>
                        </div>
                    }.into_any(),

                    SettingsTab::LatexStudio => view! {
                        <div>
                            <fieldset>
                                <legend>
                                    <span class="inline-flex items-center gap-2">
                                        <Icon kind=IconKind::Zap size=14 />
                                        "Compilation"
                                    </span>
                                </legend>
                                <p>"Control how the PDF preview stays up to date while you write."</p>
                                <div class="setting-grid two">
                                    <button
                                        type="button"
                                        class=move || if auto_compile.get() { "setting-choice selected" } else { "setting-choice" }
                                        on:click=move |_| {
                                            auto_compile.set(true);
                                            set_latex_autocompile(true);
                                        }
                                    >
                                        <strong>"Auto-compile on"</strong>
                                        <span>"Preview refreshes shortly after you stop typing"</span>
                                    </button>
                                    <button
                                        type="button"
                                        class=move || if !auto_compile.get() { "setting-choice selected" } else { "setting-choice" }
                                        on:click=move |_| {
                                            auto_compile.set(false);
                                            set_latex_autocompile(false);
                                        }
                                    >
                                        <strong>"Auto-compile off"</strong>
                                        <span>"Compile manually with the Compile button"</span>
                                    </button>
                                </div>
                            </fieldset>
                            <fieldset>
                                <legend>
                                    <span class="inline-flex items-center gap-2">
                                        <Icon kind=IconKind::Sparkles size=14 />
                                        "Automatic error repair"
                                    </span>
                                </legend>
                                <p>"Only starts after compilation fails with a real TeX error."</p>
                                <div class="setting-grid two">
                                    <button
                                        type="button"
                                        class=move || if settings.get().latex_auto_repair != Some(false) { "setting-choice selected" } else { "setting-choice" }
                                        on:click=move |_| update_settings(Box::new(|s| s.latex_auto_repair = Some(true)))
                                    >
                                        <strong>"Auto-repair on"</strong>
                                        <span>"Fix errors and recompile until successful or no safe progress is possible"</span>
                                    </button>
                                    <button
                                        type="button"
                                        class=move || if settings.get().latex_auto_repair == Some(false) { "setting-choice selected" } else { "setting-choice" }
                                        on:click=move |_| update_settings(Box::new(|s| s.latex_auto_repair = Some(false)))
                                    >
                                        <strong>"Auto-repair off"</strong>
                                        <span>"Keep your source unchanged; run the assistant manually when needed"</span>
                                    </button>
                                </div>
                            </fieldset>
                        </div>
                    }.into_any(),

                    SettingsTab::CamScanner => view! {
                        <div>
                            <fieldset>
                                <legend>"Document orientation & auto-rotation"</legend>
                                <p>"Analyze text reading lines to automatically detect and rotate sideways (90°/270°) or upside-down (180°) pages upright."</p>
                                <div style="display:flex;flex-wrap:wrap;gap:10px;margin-top:12px;">
                                    <button
                                        type="button"
                                        class="btn primary btn-sm"
                                        on:click=move |_| {
                                            dispatch_window_event("camscanner-auto-orient-active");
                                            on_close.run(());
                                        }
                                    >
                                        <Icon kind=IconKind::Compass size=14 />
                                        <span>"Auto-orient active page"</span>
                                    </button>
                                    <button
                                        type="button"
                                        class="btn secondary btn-sm"
                                        on:click=move |_| {
                                            dispatch_window_event("camscanner-auto-orient-all");
                                            on_close.run(());
                                        }
                                    >
                                        <Icon kind=IconKind::RefreshCcw size=13 />
                                        <span>"Auto-orient all pages"</span>
                                    </button>
                                    <button
                                        type="button"
                                        class="btn secondary btn-sm"
                                        on:click=move |_| {
                                            dispatch_window_event("camscanner-auto-crop-all");
                                            on_close.run(());
                                        }
                                    >
                                        <Icon kind=IconKind::Crop size=13 />
                                        <span>"Auto-crop all pages"</span>
                                    </button>
                                </div>
                            </fieldset>

                            <fieldset>
                                <legend>"Automatic processing"</legend>
                                <div class="setting-grid two">
                                    <button
                                        type="button"
                                        class=move || if settings.get().scan_auto_orient_on_import != Some(false) { "setting-choice selected" } else { "setting-choice" }
                                        on:click=move |_| update_settings(Box::new(|s| {
                                            s.scan_auto_orient_on_import = Some(s.scan_auto_orient_on_import == Some(false));
                                        }))
                                    >
                                        <strong>{move || if settings.get().scan_auto_orient_on_import != Some(false) { "Auto-orientation on" } else { "Auto-orientation off" }}</strong>
                                        <span>"Rotate sideways or upside-down pages upright on import"</span>
                                    </button>
                                    <button
                                        type="button"
                                        class=move || if settings.get().scan_auto_crop_on_import != Some(false) { "setting-choice selected" } else { "setting-choice" }
                                        on:click=move |_| update_settings(Box::new(|s| {
                                            s.scan_auto_crop_on_import = Some(s.scan_auto_crop_on_import == Some(false));
                                        }))
                                    >
                                        <strong>{move || if settings.get().scan_auto_crop_on_import != Some(false) { "Auto-detect & crop on" } else { "Auto-detect & crop off" }}</strong>
                                        <span>"Detect page edges and crop automatically"</span>
                                    </button>
                                </div>
                            </fieldset>

                            <fieldset>
                                <legend>"Export quality"</legend>
                                <div class="setting-grid three">
                                    {[
                                        (ScanQualityPreset::Small, 60u8, "Small file", "60% quality · lightest to share"),
                                        (ScanQualityPreset::Balanced, 80u8, "Balanced", "80% quality · recommended"),
                                        (ScanQualityPreset::Best, 92u8, "Best quality", "92% quality · crisp, archival"),
                                    ].into_iter().map(|(preset, q, title, desc)| view! {
                                        <button
                                            type="button"
                                            class=move || if settings.get().scan_quality_preset == Some(preset) { "setting-choice selected" } else { "setting-choice" }
                                            on:click=move |_| update_settings(Box::new(move |s| {
                                                s.scan_quality_preset = Some(preset);
                                                s.scan_quality = Some(q);
                                            }))
                                        >
                                            <strong>{title}</strong>
                                            <span>{desc}</span>
                                        </button>
                                    }).collect_view()}
                                </div>
                                <div class="settings-slider">
                                    <div class="settings-slider-head">
                                        <span>"Fine-tune quality"</span>
                                        <span class="settings-slider-value">
                                            {move || format!("{}%", settings.get().scan_quality.unwrap_or(80))}
                                        </span>
                                    </div>
                                    <input
                                        type="range"
                                        min="40"
                                        max="100"
                                        step="1"
                                        prop:value=move || settings.get().scan_quality.unwrap_or(80).to_string()
                                        on:input=move |ev| {
                                            if let Ok(q) = event_target_value(&ev).parse::<u8>() {
                                                update_settings(Box::new(move |s| {
                                                    s.scan_quality = Some(q.clamp(40, 100));
                                                    s.scan_quality_preset = Some(ScanQualityPreset::Custom);
                                                }));
                                            }
                                        }
                                    />
                                </div>
                            </fieldset>

                            <fieldset>
                                <legend>"Page size & margins"</legend>
                                <div class="setting-grid three">
                                    {[
                                        (ScanPageSize::A4, "A4", "210 × 297 mm"),
                                        (ScanPageSize::Letter, "Letter", "8.5 × 11 in"),
                                        (ScanPageSize::Fit, "Fit to image", "Matches each scan"),
                                    ].into_iter().map(|(sz, title, desc)| view! {
                                        <button
                                            type="button"
                                            class=move || if settings.get().scan_page_size == Some(sz) { "setting-choice selected" } else { "setting-choice" }
                                            on:click=move |_| update_settings(Box::new(move |s| s.scan_page_size = Some(sz)))
                                        >
                                            <strong>{title}</strong>
                                            <span>{desc}</span>
                                        </button>
                                    }).collect_view()}
                                </div>
                                <div class="setting-grid three" style="margin-top: 10px;">
                                    {[
                                        (ScanMargin::None, "No margin", "Edge-to-edge"),
                                        (ScanMargin::Small, "Small", "≈ 4 mm border"),
                                        (ScanMargin::Normal, "Normal", "≈ 8.5 mm border"),
                                    ].into_iter().map(|(mg, title, desc)| view! {
                                        <button
                                            type="button"
                                            class=move || if settings.get().scan_margin == Some(mg) { "setting-choice selected" } else { "setting-choice" }
                                            on:click=move |_| update_settings(Box::new(move |s| s.scan_margin = Some(mg)))
                                        >
                                            <strong>{title}</strong>
                                            <span>{desc}</span>
                                        </button>
                                    }).collect_view()}
                                </div>
                            </fieldset>
                        </div>
                    }.into_any(),
                }}
            </div>
        </Modal>
    }
}
