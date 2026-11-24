## Goal & Exact Issue
PDF Studio CamScanner only. Import/export stalls on large and multi-page scans; preserve formats, quality, page order, and repeated use. Use Camera applies its filter but automatic edge detection never runs and manual Auto Detect fails; retain filters and manual cropping when boundaries are unclear. First pass budget: $1.00; work in order and checkpoint before one fast check.

## Task Checklist
- [x] Task 1: Reduce CamScanner import/export work without changing formats or export quality.
- [ ] Task 2: Fix camera auto/manual detection. Trace `scan_camera_frame`, `capture_camera_frame`, `detect_crop_for_bytes`, `confident_crop_from_rgba`, and the Crop/Auto Detect handlers in `crates/pdf-studio-web/src/tools/cam_scanner.rs`; inspect `crates/pdf-studio-cv/src/edge_detector.rs` for rejected real frames. Preserve original pixels, orientation, Superscan, and manual crop fallback. Automatic detection currently uses unfiltered pixels before capture JPEG encoding, conditional on `scan_auto_crop_on_import`; manual re-decodes the source JPEG, and both reject unconfident quads. Do not change other modes or claim a root cause without confirming it.
- [ ] Task 3: Verify scanner-only regressions and responsiveness with large/multi-page PDF and ZIP import, repeated PDF/JPG/PNG exports (including changed settings/page edits), clear camera boundaries, and a no-boundary capture. Remove this file once all tasks are complete.

## Changes & Verification
- `cam_scanner.rs`: removed duplicate photo orientation fallback, rotate only small PDF thumbnails, avoid export RGBA copies, yield between export stages, defer background thumbnail processing during export, and cache the latest unchanged export up to 24 MiB. Download progress timers cannot clear newer jobs. `pdf_interop.rs`: exposed the existing neural helper within the crate; other callers are unchanged.
- `git diff --check` passed. Cargo/Trunk were unavailable, so no Rust/WASM build or browser preview was run. Compilation, browser behavior, and performance measurements still require a Rust/WASM environment.
