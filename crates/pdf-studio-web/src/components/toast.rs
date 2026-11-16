//! Toast notification context and live ARIA toast region (`Toast.tsx` port).

use crate::icons::{Icon, IconKind};
use leptos::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

static TOAST_ID_SEQ: AtomicU32 = AtomicU32::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
    Info,
}

impl ToastKind {
    pub fn css_class(self) -> &'static str {
        match self {
            Self::Success => "toast success",
            Self::Error => "toast error",
            Self::Info => "toast info",
        }
    }

    pub fn role(self) -> &'static str {
        match self {
            Self::Error => "alert",
            Self::Success | Self::Info => "status",
        }
    }

    pub fn icon(self) -> IconKind {
        match self {
            Self::Success => IconKind::CheckCircle2,
            Self::Error => IconKind::AlertCircle,
            Self::Info => IconKind::Info,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastItem {
    pub id: u32,
    pub kind: ToastKind,
    pub message: String,
}

#[derive(Clone, Copy)]
pub struct ToastContext {
    pub items: RwSignal<Vec<ToastItem>>,
}

pub fn provide_toast_context() -> ToastContext {
    let ctx = ToastContext {
        items: RwSignal::new(Vec::new()),
    };
    provide_context(ctx);
    ctx
}

pub fn use_toast() -> ToastContext {
    expect_context::<ToastContext>()
}

impl ToastContext {
    pub fn dismiss(&self, id: u32) {
        self.items.update(|list| list.retain(|t| t.id != id));
    }

    pub fn show(&self, message: impl Into<String>, kind: ToastKind) {
        let id = TOAST_ID_SEQ.fetch_add(1, Ordering::Relaxed);
        let msg = message.into();
        self.items.update(|list| {
            if list.len() >= 3 {
                let drain = list.len() - 3;
                list.drain(0..=drain);
            }
            list.push(ToastItem {
                id,
                kind,
                message: msg,
            });
        });

        let items_sig = self.items;
        let timeout_ms = if kind == ToastKind::Error { 6000 } else { 4000 };
        if let Some(win) = web_sys::window() {
            let cb = Closure::once(move || {
                items_sig.update(|list| list.retain(|t| t.id != id));
            });
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                cb.as_ref().unchecked_ref(),
                timeout_ms,
            );
            cb.forget();
        }
    }

    pub fn success(&self, message: impl Into<String>) {
        self.show(message, ToastKind::Success);
    }

    pub fn error(&self, message: impl Into<String>) {
        self.show(message, ToastKind::Error);
    }

    pub fn info(&self, message: impl Into<String>) {
        self.show(message, ToastKind::Info);
    }
}

#[component]
pub fn ToastRegion() -> impl IntoView {
    let toast = use_toast();
    view! {
        <div class="toast-region" aria-live="polite">
            <For
                each=move || toast.items.get()
                key=|item| item.id
                children=move |item: ToastItem| {
                    let id = item.id;
                    view! {
                        <div class=item.kind.css_class() role=item.kind.role()>
                            <Icon kind=item.kind.icon() size=16 />
                            <span>{item.message}</span>
                            <button
                                type="button"
                                class="toast-close"
                                aria-label="Dismiss notification"
                                on:click=move |_| toast.dismiss(id)
                            >
                                <Icon kind=IconKind::X size=13 />
                            </button>
                        </div>
                    }
                }
            />
        </div>
    }
}
