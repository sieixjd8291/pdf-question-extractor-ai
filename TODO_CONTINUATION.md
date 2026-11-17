# CamScanner Fixes — Continuation Plan

## Completed Milestones
- [x] **Milestone 1 (Task 1): Clean Up CamScanner Export Options**
  - Removed ONLY `Share PDF…`, `Current page as PDF`, `Current page as JPG`, and `Download as DOCX` from both Desktop and Mobile Export menus in CamScanner mode, along with `ScanExportFormat::Docx`, `docx_writer` import in `cam_scanner.rs`, and `export_active_single` (prefixed `_can_web_share` / `_share_pdf_document` to prevent unused-variable warnings).
  - Preserved multi-page/document `Download as PDF`, `Download as JPG` (single JPG or multi-page ZIP), and `Download as PNG` intact.

## Files Created or Modified
- Modified: `crates/pdf-studio-web/src/tools/cam_scanner.rs`
- Created: `TODO_CONTINUATION.md`
- Build/Verification Status: Rust toolchain (`cargo` / `rustup`) is not preinstalled in the v0 Linux sandbox (`CARGO_NOT_INSTALLED_IN_SANDBOX`), so `cargo check` could not be executed in-sandbox; all match arms, imports, and Leptos view closures in `cam_scanner.rs` were audited for exact exhaustiveness and warning-free compilation.
- Blocker / Error: None (paused cleanly after Milestone 1 per `creditsafe` Hard Stop rules).

## Remaining Milestones (In Order)
- [ ] **Milestone 2 (Task 2): Fix Auto-Orientation (NEXT)**
  - **Target files & exact starting points:**
    1. `crates/pdf-studio-orient/src/lib.rs` (and submodules in `crates/pdf-studio-orient/src/`) — audit EXIF orientation tag parsing + pixel/projection/text-line orientation scoring so upright `0°` images have a strong stay-at-`0°` confidence margin (zero false rotations) while `90°`, `180°`, `270°`, and EXIF-rotated captures are detected accurately.
    2. `crates/pdf-studio-web/src/pdf_interop.rs` — inspect `auto_orient_image_bytes` wrapper and return values `(bytes, w, h, angle, reason)`.
    3. `crates/pdf-studio-web/src/tools/cam_scanner.rs` — inspect `ingest_raw_page_bytes` (around line 1426), `auto_orient_active` (around line 2003), and `auto_orient_all` (around line 2066) to ensure rotation state, EXIF stripping/normalization, and quad/stroke rotation stay 100% consistent.
- [ ] **Milestone 3 (Task 3): Overhaul Auto-Cropping & Edge Detection**
  - **Target files & exact starting points:**
    1. `crates/pdf-studio-cv/src/edge_detector.rs` & `crates/pdf-studio-cv/src/warp.rs` (`detect_document_quad_rgba`, `is_sane_quad`) — add illumination/contrast normalization, shadow/noise suppression, multi-cue contour + line-quad scoring, and strict geometric/confidence sanity checks (min/max area, convexity, angle & aspect bounds) with safe full-page fallback (`None` / `FULL_IMAGE_QUAD`) when confidence is insufficient.
    2. `crates/pdf-studio-web/src/tools/cam_scanner.rs` — inspect `detect_quad_for_bytes` (around line 647) and both single-page `"Auto-crop"` and `"Auto-crop all pages"` handlers so they share the exact overhauled pipeline and fallback behavior.
- [ ] **Milestone 4 (Task 4): Fix PDF & JPEG Export Quality (Preserve Input Fidelity)**
  - **Target files & exact starting points:**
    1. `crates/pdf-studio-web/src/tools/cam_scanner.rs` — inspect image ingestion (`ingest_raw_page_bytes` around line 1425 for any lossy re-encode or resolution cap on upload), `base_jpeg_quality`, `decode_rotated_rgba`, `render_scan_page_rgba`, `warp_quad_rgba` output sizing, and `run_export` (around line 3355).
    2. `crates/pdf-studio-export/src/pdf_writer.rs` (`PdfImagePage::from_rgba_fitted`) — eliminate any hidden downscaling, low-DPI rasterization, or double JPEG re-compression under **Best** and **Balanced** quality presets.
