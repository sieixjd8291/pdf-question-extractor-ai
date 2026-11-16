pub mod app;
pub mod components;
pub mod icons;
pub mod pdf_interop;
pub mod storage;
pub mod supabase;
pub mod theme;
pub mod tools;

/// Re-exported pure-Rust WASM engines linked across all studio tools.
pub mod engines {
    pub use handwriting_engine as handwriting;
    pub use pdf_studio_core as core;
    pub use pdf_studio_cv as cv;
    pub use pdf_studio_export as export;
    pub use pdf_studio_orient as orient;
}
