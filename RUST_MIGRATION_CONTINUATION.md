# Pure-Rust 100% Feature Parity Todo & Continuation Log

> **Repository:** `sieixjd8291/pdf-question-extractor-ai`
> **Base Branch:** `rust-branch`
> **Current Working Branch:** `v0/complete-rust-parity`
> **Pre-Rust Reference Folder:** `pdf-question-extractor-ai-main(old_project)/` (excluded from Vercel deployments via `.vercelignore`).

---

## Completed Work (100% Implemented & Verified Warning-Free)

- [x] **Task 1 — Extract Non-Rust Reference Folder & Configure Workspace Ignore Rules**
  - Configured `.vercelignore` to exclude both `pdf-question-extractor-ai-main/**` and `pdf-question-extractor-ai-main(old_project)/**` so Vercel builds pure-Rust `api/rs_router.rs` + WASM `dist/` untouched.
  - Completed full line-by-line audit of `scannerFilters.ts`, `CamScanner.tsx`, `useProcessedThumbs.ts`, `usePointerSort.ts`, `AssignmentMaker.tsx`, `PageCanvas.tsx`, `TextArrangeLayer.tsx`, `pasteHtml.ts`, `SampleFontDialog.tsx`, `sampleFont.ts`, `LaTeXStudio.tsx`, `LaTeXRepairAssistant.tsx`, `QuestionCard.tsx`, and `cropper.ts`.

- [x] **Task 2 — Fix CamScanner Filter Engine & Canvas Reactivity + Full Micro-Feature Parity**
  - **`crates/pdf-studio-cv/src/filters.rs` & `crates/pdf-studio-cv/src/lib.rs`:**
    - Rewrote `apply_superscan_filter`, `apply_magic_filter`, `apply_gray_filter`, and post-filter slider adjustments (`apply_adjustments_in_place` + `unsharp_rgb`) to match `scannerFilters.ts` 100% equation-for-equation (`SuperScan` BT.601 YCbCr + 90th-percentile downsampled grid + two-scale unsharp mask + highlight snap + chroma boost; `Magic` per-channel cast-neutralizing gain + tone curve; `Grayscale` SuperScan luminance + `1.52` stroke contrast; unified `process_page_rgba`).
  - **`crates/pdf-studio-web/src/tools/cam_scanner.rs`:**
    - Decoupled top-level mode `Memo` from `pages.get()` so filter clicks and Brightness/Contrast/Sharpness/Saturation slider drags update `<canvas>` in-place via `requestAnimationFrame` without unmounting.
    - Added live processed thumbnails (`thumb_urls`), pointer drag-to-reorder with ghost card, Clean-up Eraser normalized canvas coordinates + cursor-centered wheel zoom (`1.0..=6.0`) + pan + two-finger touch pinch-zoom + `Ctrl/Cmd+Z` / `Ctrl/Cmd+Y`, `CropMagnifier` (`132px`, `2.6x`) for pointer + keyboard corner nudging, `SNAP_RELEASE_RADIUS` hysteresis, `keptManual` protection, `ResizeObserver` canvas fitting, and mobile upward Export menu.

- [x] **Task 3A — Assignment Maker Canvas Persistence, `TextArrangeLayer` Dragging, Diagram Gestures & Rich HTML Paste**
  - **`crates/pdf-studio-web/src/tools/assignment_maker.rs`:**
    - **Canvas persistence:** Replaced document reactive branching with boolean `has_paper` `Memo` + `<For each=move || 0..page_count.get() key=|idx| *idx ...>` and reactive `Signal` props (`page_count`, `page_w`, `page_h`) on `HandwritingPageArticle` so `<canvas>` never unmounts or flashes during typing, slider adjustments, or arrangement drags.
    - **`TextArrangeLayer` pointer dragging:** Implemented pointer-down / pointer-move / pointer-up drag handles for `ArrangeMode::Line`, `ArrangeMode::Word`, and `ArrangeMode::Page` with margin-box clamping (`clampDelta` parity), `snap_to_lines` vertical line-height quantization, inverse page-look rotation/zoom compensation, additive Shift/Ctrl/Meta multi-selection, and touch tap-to-select-first.
    - **Placed Diagram interactive gestures & toolbar:** Implemented pointer drag-to-move, bottom-right `.am-diagram-handle` aspect-preserving resize, pure-Rust ink-color tint toggle (`IconKind::Droplet` `"Ink"` via `tint_diagram_data_url` + `tinted_diagrams` cache, rendered interactively in preview and baked onto canvas in PDF/PNG/JPG/ZIP exports), opacity slider (`0.2..=1.0`), and delete action.
    - **Draggable page-number hotspot & page header chips:** Added `.am-pnum-hotspot` pointer drag updating `page_number_offset_x` / `page_number_offset_y` (`-600..=600` with live `ActiveGuide::PageNumber` highlight + double-click reset) and header status chips (`paperLabel`, `Custom layout`, `Adjusted`, `Flat look` / `Locked look`).
    - **Rich Clipboard HTML paste (`pasteHtml.ts` parity):** Intercepted `on:paste` on `<textarea>`, parsed `text/html` via `web_sys::DomParser` (`SupportedType::TextHtml`) converting headings, bold/italic/underline/strike, nested lists, KaTeX/MathJax annotations (`$...$` / `$$...$$`), code blocks, blockquotes, and Markdown pipe tables, inserting at UTF-16-accurate cursor selection.

- [x] **Task 3B — Pure-Rust Handwriting Sample-to-Font Pipeline & `SampleFontDialog`**
  - **`crates/pdf-studio-web/src/tools/sample_font.rs` & `assignment_maker.rs`:**
    - Added `"Make a font from a handwriting sample"` button (`IconKind::WandSparkles`) + `"Mine"` custom-font filter and persistent `localStorage` custom-font restoration (`CUSTOM_FONTS_STORAGE_KEY`).
    - Implemented pure-Rust background flattening, grid-line stripping, Otsu thresholding, connected-component extraction, row clustering, character piece segmentation (`detectSampleGlyphs` + `glyphAlign` + `glyphPriors` parity), interactive box click/merge/split/delete/re-detect tools, and `"Auto-read with AI"` (`POST /api/transcribe-handwriting` with `GEMINI_KEY_HEADER`).
    - Implemented pure-Rust bitmap contour tracing + binary TrueType/OpenType SFNT `.ttf` builder (`cmap`, `glyf`, `head`, `hhea`, `hmtx`, `loca`, `maxp`, `name`, `OS/2`, `post`), browser `FontFace` registration, active-document auto-selection, and `.ttf` download.

- [x] **Task 4 — LaTeX Studio Auto-Repair Trigger, Stop Control & Question Extractor Download Fix**
  - **`crates/pdf-studio-web/src/tools/latex_studio.rs`, `app.rs` & `pdf_interop.rs`:**
    - Wired reactive `auto_repair` signal from `AppSettings` into `LaTeXStudio` and `LaTeXRepairAssistant`.
    - Added automatic repair trigger when compilation produces a repairable TeX error (`diag.repairable && !is_compiler_timeout(&diag.log)`), guarded by `(source.len(), log_tail)` signature so identical failures never loop infinitely.
    - Added `web_sys::AbortController` + `post_json_api_with_signal` cancellation and `"Stop repair"` button in `LaTeXRepairAssistant` while `repairing` is active (also aborts automatically if `auto_repair` is turned off mid-session or on component cleanup).
    - Added live `LATEX_AUTOCOMPILE_EVENT` window listener so toggling Auto-compile in Settings updates `LaTeXStudio` immediately.
    - Updated `download_bytes` (and `download_data_url`) in `pdf_interop.rs` to use `revoke_blob_url_delayed(url, 4000)` so multi-file ZIP/PDF/PNG downloads in Question Extractor, CamScanner, LaTeX Studio, and Assignment Maker never revoke object URLs prematurely.

- [x] **Compiler & Unit Test Verification**
  - `RUSTFLAGS="-D warnings" cargo check -p pdf-studio-web --target wasm32-unknown-unknown` — **0 errors, 0 warnings**
  - `RUSTFLAGS="-D warnings" cargo check --workspace` — **0 errors, 0 warnings**
  - `cargo test --workspace` — **all unit tests passing**
  - `cargo run -p pdf-studio-xtask -- build` — **release WASM `dist/` bundle built cleanly**

---

## Remaining Steps for Next Account / Final PR Handoff

- [ ] **Task 5 — Final Interactive Browser QA, Optional Reference Cleanup & Pull Request**
  1. Connect `sieixjd8291/pdf-question-extractor-ai` on branch **`v0/complete-rust-parity`** (base branch: `rust-branch`).
  2. Run a full interactive QA pass in Preview / headless browser across all 5 tools:
     - **CamScanner:** Test SuperScan / Magic / Grayscale / Original filters, live sliders, Clean-up Eraser zoom/pan/undo, Crop magnifier, Rearrange drag-sort, and PDF/JPG/PNG/DOCX export.
     - **Assignment Maker:** Test canvas persistence while typing, Line/Word/Page arrange dragging, Diagram move/resize/ink-tint/opacity, Page-number hotspot drag + double-click reset, Rich HTML paste, and `"Make a font from a handwriting sample"` (`SampleFontDialog` -> `.ttf` creation).
     - **LaTeX Studio:** Test compile error auto-opening `LaTeXRepairAssistant`, `"Stop repair"` cancellation button, and Settings auto-compile / auto-repair toggles.
     - **Question Extractor & Book Mapper:** Verify PDF upload, question cropping, and single/ZIP/PDF downloads with 4000ms delayed blob URL revocation.
  3. **(Optional before merging PR to `rust-branch`):** Delete `RUST_MIGRATION_CONTINUATION.md` (and optionally remove `pdf-question-extractor-ai-main(old_project)/` if no longer needed for reference) so `rust-branch` stays clean.
  4. Open and merge the Pull Request from **`v0/complete-rust-parity`** -> **`rust-branch`**.
