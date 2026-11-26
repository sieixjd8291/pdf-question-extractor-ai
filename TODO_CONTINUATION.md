## Goal & Requirements
Speed up CamScanner large PDF/image imports and exports on mobile. Preserve outputs, features, and the Rust-only architecture; do not modify unrelated modes. $1 budget; no browser or production build.

## Task Checklist
- [ ] Task 1: Optimize CamScanner import/export.
  - [x] Trace image/PDF import and PDF/JPEG/PNG/ZIP export, including shared bridges and writers.
  - [x] Reduce photo analysis downsampling and avoid the full-size RGB scratch allocation in JPG export (`crates/pdf-studio-web/src/tools/cam_scanner.rs`).
  - [x] Skip unused PDF outlines and first-page dimensions for direct and ZIP imports; pass direct PDF file bytes to the existing rasterizer without a WASM round trip (`crates/pdf-studio-web/src/{pdf_interop.rs,browser/pdf.rs,tools/cam_scanner.rs}`).
  - [x] Write multi-image ZIP entries as each page finishes, without keeping a second set of encoded images (`crates/pdf-studio-export/src/zip_writer.rs`, `crates/pdf-studio-web/src/tools/cam_scanner.rs`). Keep single-image output and the legacy ZIP builder API.
  - [ ] Resume with PDF export packaging: avoid duplicating JPEG passthrough bytes before `build_pdf_from_pages` and avoid keeping encoded inputs longer than needed. Inspect `crates/pdf-studio-export/src/pdf_writer.rs` and the `run_export` closure in `crates/pdf-studio-web/src/tools/cam_scanner.rs`; leave shared callers and PDF layout unchanged.
  - [ ] Confirm Rust compilation and compare CamScanner outputs, including EXIF/crop, alpha-to-white JPG, PDF sizes/margins, and multi-page ZIP ordering. Benchmark on mobile only with permission to run browser checks.

## Changes & Verification
- Photo import keeps original bytes but uses Rust thumbnail downsampling for the analysis image. Verify crop/orientation parity on representative photos because the sampling changed.
- JPG export passes a white-composited image view to the existing Rust JPEG encoder, avoiding a full RGB scratch buffer. The PDF encoder is unchanged.
- PDF import still uses the app's existing PDF.js rasterizer; no non-Rust code or dependencies were added.
- ZIP output retains its original store method, entry names/order, headers and CRC logic. CRC calculation and copying are spread across page processing rather than deferred until the end.
- Cargo is unavailable in the workspace. The only end-of-turn validation is `git diff --check`; compilation and runtime verification remain pending.
