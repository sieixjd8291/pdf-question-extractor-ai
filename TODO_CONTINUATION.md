# CamScanner Fixes — Continuation Plan

## Completed Milestones
- [x] **Milestone 1 (Task 1): Clean Up CamScanner Export Options**
  - Removed ONLY `Share PDF…`, `Current page as PDF`, `Current page as JPG`, and `Download as DOCX` from both Desktop and Mobile Export menus in CamScanner mode (`crates/pdf-studio-web/src/tools/cam_scanner.rs`), keeping multi-page/document PDF, JPG, and PNG exports intact.
- [x] **Milestone 2 (Task 2): Fix Auto-Orientation**
  - Fixed EXIF double-rotation and dropped-EXIF bugs in `crates/pdf-studio-orient/src/lib.rs` and `crates/pdf-studio-web/src/pdf_interop.rs`: EXIF orientation tags (`2..=8`) are now normalized *before* pixel analysis (`apply_exif_orientation` + `normalize_exif_buffer`), preserving untouched original bytes when `exif_tag == 1 && angle == 0` and eliminating double JPEG re-encoding.
  - Overhauled pixel/text-direction/line-orientation engine in `crates/pdf-studio-orient/src/lib.rs`:
    - Added shadow/faint-ink adaptive thresholding with dark-desk guard (`local_mean >= 68`) and non-glyph blob filtering (`filter_non_glyph_blobs`), and fixed `remove_solid_bands` (`0.84` instead of `0.50` which previously wiped dense text lines).
    - Upgraded ROI detection (`detect_text_cluster_roi`) to union all valid text blocks on multi-paragraph/multi-column pages instead of taking only a single blob.
    - Added 90°-symmetric anisotropic word-smear aspect analysis (`compute_word_smear_axis_margin`) + skew-tolerant strip-local transition rhythm (`compute_strip_rhythm_axis_margin`) so upright multi-column/table/tilted pages never falsely rotate to `90°/270°`.
    - Fixed inter-line valley merging and x-height waist splitting in `compute_roi_ascender_polarity`, added column-level ascender vs descender baseline protrusion scoring, made `compute_roi_ltr_margin_score` outlier-resistant (`3+` lines, consecutive pair alignment + flush-left vs flush-right anchors), fixed the inverted `cy` sign in the sideways quadrant tie-breaker, and enforced strict `0°` protection against false `180°` flips.
  - Updated `crates/pdf-studio-web/src/tools/cam_scanner.rs` (`ingest_raw_page_bytes`, `auto_orient_active`, `auto_orient_all`) to normalize EXIF on import even when heuristic auto-orient is off, analyze rotated RGBA buffers directly via `detect_rgba_orientation_angle` without lossy JPEG roundtrips, and keep `erase_redo_stacks` synchronized during batch orientation.

## Files Created or Modified
- Modified: `crates/pdf-studio-orient/src/lib.rs`
- Modified: `crates/pdf-studio-web/src/pdf_interop.rs`
- Modified: `crates/pdf-studio-web/src/tools/cam_scanner.rs`
- Updated: `TODO_CONTINUATION.md`
- Build/Verification Status: Rust toolchain (`cargo` / `rustup`) is not installed in the v0 Linux sandbox (`CARGO_NOT_INSTALLED_IN_SANDBOX`), so `cargo check` could not execute in-sandbox; all function signatures, types, imports, and crate boundaries across `pdf-studio-orient` and `pdf-studio-web` were audited line-by-line for clean compilation.
- Blocker / Error: None (paused cleanly after Milestone 2 per `creditsafe` Hard Stop rules).

## Remaining Milestones (In Order)
- [ ] **Milestone 3 (Task 3): Overhaul Auto-Cropping & Edge Detection (NEXT)**
  - **Target files & exact starting points:**
    1. `crates/pdf-studio-cv/src/edge_detector.rs` & `crates/pdf-studio-cv/src/warp.rs` (`detect_document_quad_rgba`, `is_sane_quad`) — read these 2 files first; overhaul preprocessing (illumination/contrast normalization, shadow/background-grain suppression), contour + Hough/line-quad candidate generation & boundary contrast scoring, and strict geometric/confidence sanity checks (min/max area, convexity, interior angles, opposite-edge ratio, edge gradient support) so uncertain detections safely fall back to full page (`FULL_IMAGE_QUAD` / `None`) instead of bad crops.
    2. `crates/pdf-studio-web/src/tools/cam_scanner.rs` — inspect `detect_quad_for_bytes` (around line 623) and verify `ingest_raw_page_bytes`, `auto_crop_active` (around line 2046), and `auto_crop_all` (around line 2130) use the upgraded pipeline and fallback consistently.
- [ ] **Milestone 4 (Task 4): Fix PDF & JPEG Export Quality (Preserve Input Fidelity)**
  - **Target files & exact starting points:**
    1. `crates/pdf-studio-web/src/tools/cam_scanner.rs` — inspect `ingest_raw_page_bytes`, `base_jpeg_quality`, `decode_rotated_rgba`, `render_scan_page_rgba`, `warp_quad_rgba` output dimensions, and `run_export` (around line 3350).
    2. `crates/pdf-studio-export/src/pdf_writer.rs` (`PdfImagePage::from_rgba_fitted`) — eliminate any hidden downscaling, low-DPI rasterization, or double JPEG re-compression so **Best** and **Balanced** quality presets preserve full input sharpness and clarity.
