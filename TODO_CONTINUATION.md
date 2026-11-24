## Goal & Exact Issue
PDF Studio CamScanner only. Import/export stalls on large and multi-page scans; preserve formats, quality, page order, and repeated use. Use Camera applies its filter but automatic edge detection never runs and manual Auto Detect fails; retain filters and manual cropping when boundaries are unclear. First pass budget: $1.00; work in order and checkpoint before one fast check.

## Task Checklist
- [x] Task 1: Reduce CamScanner import/export work without changing formats or export quality.
- [x] Task 2: Implement camera-specific automatic/manual detection using unfiltered pixels, reuse a detected crop in the editor, and retain manual handles if detection is inconclusive. Orientation, Superscan, and import detection are unchanged. Real-camera behavior is pending Task 3.
- [ ] Task 3: Verify scanner regressions and responsiveness in a Rust/WASM environment. Remove this file once verification succeeds.
  - [x] Add a focused export cache test covering unchanged repeats and changes to pages, format, compression, quality, page size, margins, and filename.
  - [x] Verify the WASM app compiles. Vercel Preview for scanner code commit `066d29a` is Ready; it runs `scripts/vercel-build.sh` and `pdf-studio-xtask build-web`.
  - [ ] Run the focused Rust tests: `camera_crop_finds_a_sheet_and_leaves_blank_frames_uncropped` (`pdf-studio-cv`) and `repeat_export_cache_requires_matching_pages_format_and_settings` (`pdf-studio-web`).
  - [ ] In CamScanner, import a large multi-page PDF and a ZIP of images; confirm UI progress, page count, and order. Export PDF/JPG/PNG twice, then edit or reorder pages and change quality or PDF layout; confirm the downloaded files reflect each change. Capture a clear sheet with automatic cropping on, retry Auto Detect in Crop, then capture a scene without clear edges and confirm manual handles and Superscan still work.

## Changes & Verification
- `cam_scanner.rs`: removed duplicate photo orientation fallback, rotate only small PDF thumbnails, avoid export RGBA copies, yield between export stages, defer background thumbnail processing during export, and cache the latest unchanged export up to 24 MiB. Download progress timers cannot clear newer jobs. `pdf_interop.rs`: exposed the existing neural helper within the crate; other callers are unchanged.
- Camera Task 2: `cam_scanner.rs` uses a camera-specific detector on unfiltered upright frames and for crop actions (cached source quad if available, otherwise retry unfiltered source JPEG); `edge_detector.rs` adds a four-visible-edge fallback with geometry, paper, and ink guards while preserving the existing scanner/import path; `pdf-studio-cv/src/lib.rs` adds clear-sheet and boundaryless fixtures. Real frames not reproduced in sandbox.
- Task 3: `git diff --check` passed. [Vercel Preview](https://pdf-question-extractor-5swl15zq6-cung2-2046.vercel.app) is Ready for `066d29a`, confirming the configured WASM production build passed. The build doesn't run Rust tests. Cargo/Trunk are unavailable in the workspace, and the browser scenarios and performance remain unverified.
