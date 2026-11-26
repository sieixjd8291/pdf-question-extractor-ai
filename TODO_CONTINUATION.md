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
  - [ ] With Cargo and the WASM target available, run `cargo check --locked --target wasm32-unknown-unknown -p pdf-studio-web -p pdf-studio-export --tests`. Run the focused writer and scanner regression tests in CI or when explicitly allowed.
  - [ ] Compare real photos with rotated/mirrored EXIF and auto-crop. Verify one-page JPEG/PNG, multi-page ZIP order, and PDF Fit/A4/Letter dimensions and margins. Benchmark large files on mobile only with permission for browser checks.

## Changes & Verification
- `cam_scanner.rs`: Photo analysis uses thumbnail downsampling while preserving originals. The PDF/JPG download paths share the white-compositing view with the existing JPEG encoder. The currently unused share callback is unchanged.
- `browser/pdf.rs` and `pdf_interop.rs`: Scanner-only PDF opening still uses the existing PDF.js rasterizer. No dependencies or non-Rust source were added.
- `pdf_writer.rs` and `zip_writer.rs`: Preserve stream layout, JPEG bytes on passthrough, and stored ZIP headers and filenames. Release owned page payloads earlier.
- Cargo, rustc, and rustup are unavailable on PATH. End-of-turn fallback is `git diff --check`; Rust compilation, tests, and runtime/mobile verification remain pending.
- GitHub reports a failed Vercel preview for `fce0a50` (`dpl_911Ex2J2KBidH3fmLw3LTEhdn2U9`). The chat's Vercel team cannot access that deployment's logs, so its failure cause is unverified.
