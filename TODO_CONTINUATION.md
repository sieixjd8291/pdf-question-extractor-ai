## Goal & Exact Issue
PDF Studio CamScanner only. Import/export stalls on large and multi-page scans; preserve formats, quality, page order, and repeated use. Use Camera applies its filter but automatic edge detection never runs and manual Auto Detect fails; retain filters and manual cropping when boundaries are unclear. First pass budget: $1.00; work in order and checkpoint before one fast check.

## Task Checklist
- [x] Task 1: Reduce CamScanner import/export work without changing formats or export quality.
- [x] Task 2: Implement camera-specific automatic/manual detection using unfiltered pixels, reuse a detected crop in the editor, and retain manual handles if detection is inconclusive. Orientation, Superscan, and import detection are unchanged. Real-camera behavior is pending Task 3.
- [ ] Task 3: Verify scanner-only regressions and responsiveness with large/multi-page PDF and ZIP import, repeated PDF/JPG/PNG exports (including changed settings/page edits), clear camera boundaries, and a no-boundary capture. Remove this file once all tasks are complete.

## Changes & Verification
- `cam_scanner.rs`: removed duplicate photo orientation fallback, rotate only small PDF thumbnails, avoid export RGBA copies, yield between export stages, defer background thumbnail processing during export, and cache the latest unchanged export up to 24 MiB. Download progress timers cannot clear newer jobs. `pdf_interop.rs`: exposed the existing neural helper within the crate; other callers are unchanged.
- Camera Task 2: `cam_scanner.rs` uses a camera-specific detector on unfiltered upright frames and for crop actions (cached source quad if available, otherwise retry unfiltered source JPEG); `edge_detector.rs` adds a four-visible-edge fallback with geometry, paper, and ink guards while preserving the existing scanner/import path; `pdf-studio-cv/src/lib.rs` adds clear-sheet and boundaryless fixtures. Real frames not reproduced in sandbox.
- `git diff --check` passed for Tasks 1 and 2. Cargo/Trunk were unavailable, so no Rust/WASM build or browser preview was run. Task 3 requires a Rust/WASM environment to compile, run the new fixtures, and verify browser behavior and import/export performance.
