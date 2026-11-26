## Goal & Requirements
Speed up CamScanner large PDF/image imports and exports on mobile. Preserve outputs, features, and the Rust-only architecture; do not modify unrelated modes. No browser checks or production builds under the active creditsafe workflow.

## Task Checklist
- [x] Task 1: Optimize CamScanner import/export.
  - [x] Trace image/PDF import and PDF/JPEG/PNG/ZIP export, including shared bridges and writers.
  - [x] Reduce photo analysis downsampling and avoid full-size RGB scratch for JPG export (`crates/pdf-studio-web/src/tools/cam_scanner.rs`).
  - [x] Skip unused PDF metadata for direct and ZIP imports; pass direct PDF bytes to the same rasterizer without a WASM round trip (`crates/pdf-studio-web/src/{pdf_interop.rs,browser/pdf.rs,tools/cam_scanner.rs}`).
  - [x] Write multi-image ZIP entries page by page while preserving the legacy API and single-image downloads (`crates/pdf-studio-export/src/zip_writer.rs`, `crates/pdf-studio-web/src/tools/cam_scanner.rs`).
  - [x] Borrow passthrough JPEG streams, avoid full-size RGB scratch on edited PDF pages, fit pages in place, and release owned JPEGs as they are embedded without changing PDF layout or the legacy writer entry point (`crates/pdf-studio-export/src/pdf_writer.rs`, `crates/pdf-studio-web/src/tools/cam_scanner.rs`).
- [ ] Task 2: Verify compilation and output parity.
  - [x] Add tests for PDF byte parity, geometry and cross-reference offsets; JPEG white compositing and EXIF mirrored thumbnail geometry; and ZIP method, CRC, order and central directory pointers (`pdf_writer.rs`, `cam_scanner.rs`, `zip_writer.rs`).
  - [x] Prepare isolated stable Rust with `wasm32-unknown-unknown` and pass `cargo check --locked --target wasm32-unknown-unknown -p pdf-studio-web -p pdf-studio-export --tests`.
  - [x] Check for existing test results on `97e4ce8`: GitHub lists only Vercel Preview Comments; no Rust regression execution is recorded.
  - [ ] When test compilation is allowed, run only these native regressions in CI or a Rust-enabled workspace:
    - `cargo test --locked -p pdf-studio-export --lib -- mixed_jpeg_payloads_match_legacy_pdf_bytes incremental_zip_keeps_stored_headers_and_entry_order`
    - `cargo test --locked -p pdf-studio-web --lib -- scanner_jpeg_matches_legacy_white_compositing photo_analysis_thumbnail_preserves_exif_mirroring_and_aspect_ratio`
  - [ ] With browser verification explicitly allowed, compare against `rust-branch` using high-res photos with EXIF tags 2, 5, 6, and 8 and an angled document for auto-crop. Check one-page JPEG/PNG, multi-page ZIP names/order, PDF Fit/A4/Letter margins, and direct vs ZIP-embedded PDF import order. Time the same large imports/exports on mobile.

## Changes & Verification
- `cam_scanner.rs`: Photo analysis uses thumbnail downsampling while preserving originals. The PDF/JPG download paths share the white-compositing view with the existing JPEG encoder. The currently unused share callback is unchanged.
- `browser/pdf.rs` and `pdf_interop.rs`: Scanner-only PDF opening still uses the existing PDF.js rasterizer. No dependencies or non-Rust source were added.
- `pdf_writer.rs` and `zip_writer.rs`: Preserve stream layout, JPEG bytes on passthrough, and stored ZIP headers and filenames. Release owned page payloads earlier.
- WASM type check passed for `pdf-studio-web` and `pdf-studio-export`, including test targets, under Rust 1.100.0. If still present, reuse `/tmp/camscanner-rust` (`CARGO_HOME` ends in `/cargo`, `RUSTUP_HOME` in `/rustup`, and `CARGO_TARGET_DIR` in `/target`). No tests, browser checks, or production builds were run.
- GitHub reported a failed Vercel preview for `fce0a50` (`dpl_911Ex2J2KBidH3fmLw3LTEhdn2U9`); its logs are inaccessible to this workspace. The passing WASM type check does not establish deployment readiness.
