//! Pure-Rust port of `src/theme.ts`: Light / Dark / System theme manager.

use crate::storage::{storage_get, storage_set};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePreference {
    Light,
    Dark,
    System,
}

impl ThemePreference {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }

    pub fn from_str(raw: &str) -> Self {
        match raw.trim() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn next_in_cycle(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
            Self::System => Self::Light,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light theme",
            Self::Dark => "Dark theme",
            Self::System => "Follow system theme",
        }
    }
}

pub const THEME_STORAGE_KEY: &str = "pdf-studio-theme";
pub const THEME_EVENT: &str = "pdf-studio-theme-change";

pub fn get_stored_theme() -> ThemePreference {
    storage_get(THEME_STORAGE_KEY)
        .map(|s| ThemePreference::from_str(&s))
        .unwrap_or(ThemePreference::System)
}

pub fn resolve_theme(pref: ThemePreference) -> &'static str {
    match pref {
        ThemePreference::Light => "light",
        ThemePreference::Dark => "dark",
        ThemePreference::System => {
            let prefers_dark = web_sys::window()
                .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
                .map(|mql| mql.matches())
                .unwrap_or(false);
            if prefers_dark {
                "dark"
            } else {
                "light"
            }
        }
    }
}

pub fn apply_theme(pref: ThemePreference) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let Some(doc) = win.document() else {
        return;
    };
    let resolved = resolve_theme(pref);
    if let Some(root) = doc.document_element() {
        match pref {
            ThemePreference::System => {
                let _ = root.remove_attribute("data-theme");
            }
            ThemePreference::Light | ThemePreference::Dark => {
                let _ = root.set_attribute("data-theme", pref.as_str());
            }
        }
        if let Ok(html_el) = root.dyn_into::<web_sys::HtmlElement>() {
            let _ = html_el.style().set_property("color-scheme", resolved);
        }
    }
    if let Ok(Some(meta)) = doc.query_selector("meta[name=\"theme-color\"]") {
        let color = if resolved == "dark" {
            "#14171c"
        } else {
            "#f6f7f9"
        };
        let _ = meta.set_attribute("content", color);
    }
    let init = web_sys::CustomEventInit::new();
    init.set_detail(&wasm_bindgen::JsValue::from_str(pref.as_str()));
    if let Ok(ev) = web_sys::CustomEvent::new_with_event_init_dict(THEME_EVENT, &init) {
        let _ = win.dispatch_event(&ev);
    }
}

pub fn set_theme_preference(pref: ThemePreference) {
    let _ = storage_set(THEME_STORAGE_KEY, pref.as_str());
    apply_theme(pref);
}

pub fn init_theme() {
    apply_theme(get_stored_theme());
    let Some(win) = web_sys::window() else {
        return;
    };
    if let Ok(Some(mql)) = win.match_media("(prefers-color-scheme: dark)") {
        let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |_ev: web_sys::Event| {
            if get_stored_theme() == ThemePreference::System {
                apply_theme(ThemePreference::System);
            }
        });
        let _ = mql.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}
