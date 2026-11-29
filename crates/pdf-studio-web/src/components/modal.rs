//! Accessible `Modal` and `ConfirmDialog` components (`Modal.tsx` & `ConfirmDialog.tsx` ports).

use crate::icons::{Icon, IconKind};
use leptos::prelude::*;

#[component]
pub fn Modal(
    #[prop(into)] title: String,
    #[prop(optional, into)] title_icon: Option<IconKind>,
    #[prop(optional, into)] eyebrow: Option<String>,
    #[prop(into)] close_label: String,
    on_close: Callback<()>,
    #[prop(default = "md")] width: &'static str,
    #[prop(optional, into)] class_name: String,
    #[prop(optional, into)] body_class: String,
    #[prop(optional)] header_actions: Option<Children>,
    #[prop(optional)] footer: Option<Children>,
    #[prop(optional)] mobile_panes: Option<(&'static str, &'static str, RwSignal<bool>)>,
    children: Children,
) -> impl IntoView {
    let width_class = if width == "md" { "" } else { width };
    let panel_class = format!("modal-panel {width_class} {class_name}")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let body_cls = format!("modal-body {body_class}")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    view! {
        <div
            class="modal-backdrop"
            on:keydown=move |ev| {
                if ev.key() == "Escape" {
                    on_close.run(());
                }
            }
            on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    on_close.run(());
                }
            }
        >
            <div
                class=panel_class
                role="dialog"
                aria-modal="true"
                tabindex="-1"
                on:click=move |ev| ev.stop_propagation()
            >
                <header class="modal-header">
                    <div class="modal-heading">
                        {eyebrow.map(|eb| view! { <span class="eyebrow">{eb}</span> })}
                        <h2>
                            <span class="inline-flex items-center gap-2">
                                {title_icon.map(|ic| view! { <Icon kind=ic size=18 /> })}
                                {title}
                            </span>
                        </h2>
                    </div>
                    <div class="modal-header-actions">
                        {header_actions.map(|ha| ha())}
                        <button
                            type="button"
                            class="icon-button"
                            aria-label=close_label
                            on:click=move |_| on_close.run(())
                        >
                            <Icon kind=IconKind::X size=18 />
                        </button>
                    </div>
                </header>
                {mobile_panes.map(|(preview, controls, show_controls)| view! {
                    <div class="modal-mobile-panes" role="group" aria-label="View">
                        <button
                            type="button"
                            class="btn secondary"
                            aria-pressed=move || (!show_controls.get()).to_string()
                            on:click=move |_| show_controls.set(false)
                        >{preview}</button>
                        <button
                            type="button"
                            class="btn secondary"
                            aria-pressed=move || show_controls.get().to_string()
                            on:click=move |_| show_controls.set(true)
                        >{controls}</button>
                    </div>
                })}
                <div
                    class=body_cls
                    class:modal-controls-active=move || mobile_panes.is_some_and(|(_, _, show_controls)| show_controls.get())
                >{children()}</div>
                {footer.map(|f| view! { <footer class="modal-footer">{f()}</footer> })}
            </div>
        </div>
    }
}

#[component]
pub fn ConfirmDialog(
    #[prop(into)] title: String,
    #[prop(into)] message: String,
    #[prop(default = "Confirm".to_string(), into)] confirm_label: String,
    #[prop(default = false)] danger: bool,
    on_confirm: Callback<()>,
    on_close: Callback<()>,
) -> impl IntoView {
    let icon_cls = if danger {
        "confirm-icon danger"
    } else {
        "confirm-icon"
    };
    let btn_cls = if danger {
        "btn danger-solid"
    } else {
        "btn primary"
    };

    view! {
        <div
            class="modal-backdrop"
            style="z-index: 70;"
            on:keydown=move |ev| {
                if ev.key() == "Escape" {
                    on_close.run(());
                }
            }
            on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    on_close.run(());
                }
            }
        >
            <div
                class="modal-panel sm confirm-panel"
                role="alertdialog"
                aria-modal="true"
                aria-labelledby="confirm-title"
                aria-describedby="confirm-message"
                tabindex="-1"
                on:click=move |ev| ev.stop_propagation()
            >
                <div class="confirm-body">
                    <span class=icon_cls>
                        <Icon kind=IconKind::TriangleAlert size=17 />
                    </span>
                    <div>
                        <h2 id="confirm-title">{title}</h2>
                        <p id="confirm-message">{message}</p>
                    </div>
                </div>
                <footer class="confirm-actions">
                    <button type="button" class="btn quiet" on:click=move |_| on_close.run(())>
                        "Cancel"
                    </button>
                    <button
                        type="button"
                        class=btn_cls
                        on:click=move |_| {
                            on_confirm.run(());
                            on_close.run(());
                        }
                    >
                        {confirm_label}
                    </button>
                </footer>
            </div>
        </div>
    }
}
