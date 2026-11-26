## Goal & Requirements
Speed up CamScanner large PDF/image imports and exports on mobile. Preserve outputs, features, and the Rust-only architecture; do not modify unrelated modes. $1 budget; no browser or production build.

## Task Checklist
- [ ] Task 1: Optimize CamScanner import/export.
  - [x] Trace image/PDF import and PDF/JPEG/PNG/ZIP export, including shared bridges and writers.
  - [x] Reduce photo analysis downsampling and avoid the full-size RGB scratch allocation in JPG export (`crates/pdf-studio-web/src/tools/cam_scanner.rs`).
  - [ ] Resume with scanner-only PDF import: direct and ZIP imports use the general PDF opener, which resolves outlines and first-page dimensions the scanner never reads. Add a scan-specific raster-only opening path through `crates/pdf-studio-web/src/pdf_interop.rs` and `src/browser/pdf.rs`; keep other callers unchanged.
  - [ ] Reduce PDF/ZIP packaging copies and main-thread stalls while retaining image quality, order, PDF layout, and archive format. Inspect `crates/pdf-studio-export/src/{pdf_writer,zip_writer}.rs`; preserve other modes' behavior.
  - [ ] Confirm Rust compilation and compare CamScanner outputs, including EXIF/crop, alpha-to-white JPG, PDF sizes/margins, and multi-page ZIP ordering. Benchmark on mobile only with permission to run browser checks.

## Changes & Verification
- Photo import keeps original bytes but uses Rust thumbnail downsampling for the analysis image. Verify crop/orientation parity on representative photos because the sampling changed.
- JPG export passes a white-composited image view to the existing Rust JPEG encoder, avoiding a full RGB scratch buffer. The PDF encoder is unchanged.
- Cargo was not found on PATH. The only end-of-turn validation is `git diff --check`; compilation and runtime verification remain pending.
