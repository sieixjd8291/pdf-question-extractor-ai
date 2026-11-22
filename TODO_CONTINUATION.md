# TODO Continuation — CamScanner & PDF Studio Fixes

## Goal & Exact Issue
Work strictly inside the CamScanner module (including PDF Studio) of the Rust/WASM web app (`crates/pdf-studio-web`, `crates/pdf-studio-orient`, `crates/pdf-studio-cv`, `crates/pdf-studio-export`) without altering unrelated features, layouts, or workflows.

1. **Import & Export Latency During Sign-In**: Image/file import and PDF export take a very long time during/around sign-in (blocking auth/sync checks, token refreshes, network calls, or heavy synchronous processing). Must execute rapidly while keeping sign-in/account state intact and running non-critical sync/auth work asynchronously in the background.
2. **Broken Image Orientation (90° Left/Right & Already Upright)**: Many images are left rotated 90° CW/CCW or lose proper upright alignment. Already-upright images must stay upright; 90° left/right rotated images must be properly oriented. Must NOT rely solely on EXIF metadata (EXIF may be wrong or missing); must avoid double-rotation while preserving manual rotate controls and valid rendering.
3. **Uneven Cropping & Edge Detection Failures**: Cropping is uneven and edge detection fails completely on some scans. Overhaul edge detection and crop boundary calculation (preprocessing, thresholds, aspect ratios, coordinate mapping, sensible fallback bounds) while preserving manual crop handles and preview/apply controls.

## Task Checklist
- [x] **Task 1: Cut Import & Export Latency During Sign-In**
  - [x] Inspect import and PDF export pipelines in `crates/pdf-studio-web/src/tools/cam_scanner.rs`, `crates/pdf-studio-web/src/supabase.rs`, `crates/pdf-studio-web/src/storage.rs`, and `crates/pdf-studio-export/src/pdf_writer.rs`
  - [x] Eliminate blocking auth/sign-in/cloud-sync waits and unnecessary heavy bottlenecks during import and PDF export; defer non-critical sync/auth work to background tasks
  - [x] Ensure unauthenticated and signed-in flows remain fast and never hang or fail
- [x] **Task 2: Fix Image Orientation (90° Left/Right & Already Upright)**
  - [x] Inspect `crates/pdf-studio-orient/src/lib.rs` and orientation usage in `crates/pdf-studio-web/src/tools/cam_scanner.rs`
  - [x] Fix content-based orientation detection (not trusting potentially wrong EXIF), dimension swaps, and post-crop/export orientation handling so upright images stay upright and 90° CW/CCW images rotate accurately without double-rotation
  - [x] Preserve manual rotate controls and valid rendering
- [ ] **Task 3: Fix Uneven Cropping & Edge Detection Failures**
  - [ ] Inspect `crates/pdf-studio-cv/src/edge_detector.rs`, `crates/pdf-studio-cv/src/warp.rs`, and crop UI/coordinate mapping in `crates/pdf-studio-web/src/tools/cam_scanner.rs`
  - [ ] Overhaul preprocessing, edge/contour detection, quad ordering/aspect-ratio handling, and coordinate mapping with reliable fallback crop bounds for low-contrast/cluttered/border scans
  - [ ] Preserve manual crop handles and preview/apply controls

## Changes & Verification
- Modified files:
  - `crates/pdf-studio-web/src/supabase.rs`: added `is_supabase_configured`, offline/unconfigured fast-paths, 8s `AbortController` timeout in `supabase_json_request`, non-blocking `provide_auth_context`, and background-deferred `record_and_sync_activity`.
  - `crates/pdf-studio-export/src/pdf_writer.rs`: eliminated full-frame `rgba.to_vec()` clone and added opaque-pixel fast-path in `PdfImagePage::from_rgba`.
  - `crates/pdf-studio-orient/src/lib.rs`: exposed `read_exif_orientation` and `apply_exif_orientation`; tightened `compute_word_smear_axis_margin` (`gap_r`, `max_line_thick`) to prevent merging horizontal lines into false vertical blobs; strengthened `axis_is_vertical` consensus and added LTR-margin / quadrant-prior / sideways-landscape tie-breakers so upright images stay upright and 90° CW/CCW images rotate reliably.
  - `crates/pdf-studio-web/src/tools/cam_scanner.rs`: eliminated double full-res JPEG decode/encode in `ingest_raw_page_bytes`; switched import orientation to content-first (EXIF only as unclear-axis fallback or 90°/270° tie-breaker) with single-pass EXIF stripping to prevent double-rotation; added 40ms throttled `maybe_yield_browser_paint` in `handle_file_list` and `run_export`; triggered `download_bytes` immediately before toast/activity sync.
- Latest verification: `git diff --check` passed (exit 0). Note: `cargo` is not installed in this sandbox; local/CI `cargo check` / `cargo test` verification is required.
