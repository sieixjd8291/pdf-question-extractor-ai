fn main() {
    #[cfg(target_arch = "wasm32")]
    leptos::mount::mount_to_body(pdf_studio_web::app::App);
}
