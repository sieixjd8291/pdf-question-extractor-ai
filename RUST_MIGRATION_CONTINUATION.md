# Pure-Rust 100% Feature Parity Todo & Continuation Log

> **Repository:** `sieixjd8291/pdf-question-extractor-ai`
> **Base Branch:** `rust-branch`
> **Current Working Branch:** `v0/full-feature-parity-rust`
> **Extracted Pre-Rust Reference Folder:** `pdf-question-extractor-ai-main/` (committed directly inside the repository as a normal folder for 1:1 line-by-line reference; excluded from Vercel deployments via `.vercelignore`).

---

## Completed Work (100% Done & Verified Warning-Free)

- [x] **Task 1 — Extract Non-Rust Reference Folder & Configure Workspace Ignore Rules**
  - Extracted uploaded `pdf-question-extractor-ai-main.zip` as normal folder `pdf-question-extractor-ai-main/` in repo root.
  - Added `pdf-question-extractor-ai-main/**` to `.vercelignore` so Vercel builds pure-Rust `api/rs_router.rs` + WASM `dist/` untouched.
  - Completed full line-by-line audit of `scannerFilters.ts`, `CamScanner.tsx`, `useProcessedThumbs.ts`, `usePointerSort.ts`, `AssignmentMaker.tsx`, `PageCanvas.tsx`, `TextArrangeLayer.tsx`, `pasteHtml.ts`, `SampleFontDialog.tsx`, `sampleToFont.ts`, `LaTeXStudio.tsx`, `LaTeXRepairAssistant.tsx`, `QuestionCard.tsx`, and `cropper.ts`.

- [x] **Task 2 — Fix CamScanner Filter Engine & Canvas Reactivity + Full Micro-Feature Parity**
  - **`crates/pdf-studio-cv/src/filters.rs` & `crates/pdf-studio-cv/src/lib.rs`:**
    - Rewrote `apply_superscan_filter`, `apply_magic_filter`, `apply_gray_filter`, and `Original` + post-filter slider adjustments (`apply_adjustments_in_place` + `unsharp_rgb`) to match `pdf-question-extractor-ai-main/src/lib/scannerFilters.ts` 100% equation-for-equation:
      - `SuperScan`: BT.601 full-range YCbCr decomposition, downsampled grid `step = clamp(round(min(w,h)/140), 2, 10)`, 90th-percentile local background with `3x3` `[1,2,1]` smoothing, `BG_REF = 242` regional gain (`gain <= 3.6`, `lum > 246 -> 255`), two-scale unsharp mask (`fine r=1 * 0.85 + mid r=3 * 0.40`), `highlightT = smoothstep(188..240)`, ink boost `t^1.35 * 22`, highlight snap `>248 -> 255`, and `chromaScale = clamp(sqrt(gain), 1.0, 1.55)`.
      - `Magic`: Per-channel 90th-percentile local background, cast-neutralizing gain `clamp(meanBg / bgC, 0.6, 1.6)`, tone curve `clamp(rho / 0.92, 0, 1)` with `highlightSnap > 0.96 -> 255` and `pow(v, 1.45) * 255`, plus `1.35` chroma boost around neutral gray.
      - `Grayscale`: `SuperScan` base converted to luminance `(77R + 150G + 29B) >> 8` with `255 - (255 - lum) * 1.52` stroke contrast boost.
      - Added `process_page_rgba` unified helper (`apply_rotation_90n` -> `perspective_warp_rgba` -> `apply_scan_filter` -> `apply_erase_strokes_rgba`).
  - **`crates/pdf-studio-web/src/tools/cam_scanner.rs`:**
    - Fixed root reactivity bug: decoupled top-level mode `Memo` (`Landing | Camera | Arranging | Editor`) from `pages.get()` so clicking filter tiles or dragging Brightness/Contrast/Sharpness/Saturation sliders updates `<canvas>` in-place via `requestAnimationFrame` without ever unmounting `<canvas>` or `<input type="range">`.
    - Added live processed thumbnails (`thumb_urls` reactive effect rendering cropped + filtered + adjusted + erased previews) in both editor filmstrip and Rearrange grid (`useProcessedThumbs` parity).
    - Added pointer-based drag-to-reorder (`usePointerSort` parity) with floating ghost preview card for mouse & touch.
    - Clean-up Eraser parity: canvas-rect normalized coordinates (`getBoundingClientRect` accurate under any zoom/pan), cursor-centered mouse wheel zoom (`1.0..=6.0`), Ctrl/middle-button pan drag, two-finger touch pinch-zoom + pan, `Ctrl/Cmd+Z` & `Ctrl/Cmd+Y` keyboard undo/redo, and `brushPx * 2` cursor ring with `data-mode`.
    - Crop mode parity: `CropMagnifier` (`132px`, `2.6x`) shown during both pointer drag and keyboard-focused corner (`focused_corner` 1..4 / Arrows / Shift+Arrows), corner snap hysteresis (`SNAP_RELEASE_RADIUS = 34px`), `keptManual` protection in `auto_crop_all`, reactive auto-orient / auto-crop trigger when toggled ON in Settings, upward mobile Export menu, `ResizeObserver` canvas fitting, and full-width safe filenames.
  - **Prepared dependencies & icons for Task 3:**
    - Added `ClipboardEvent`, `DomParser`, `SupportedType`, `FocusEvent`, `HtmlCollection`, `Node`, `NodeList`, `WheelEvent` features to `crates/pdf-studio-web/Cargo.toml`.
    - Added `IconKind::WandSparkles`, `IconKind::Merge`, and `IconKind::Droplet` to `crates/pdf-studio-web/src/icons.rs`.

---

## Remaining Tasks to Continue in Next Session / Account

- [ ] **Task 3 — Port Assignment Maker Canvas Persistence, Dragging, Diagram Tools, Paste & Sample-to-Font in Rust**
  - **Reference files to mirror 1:1:**
    - `pdf-question-extractor-ai-main/src/components/AssignmentMaker.tsx`
    - `pdf-question-extractor-ai-main/src/components/assignment/PageCanvas.tsx`
    - `pdf-question-extractor-ai-main/src/components/assignment/TextArrangeLayer.tsx`
    - `pdf-question-extractor-ai-main/src/components/assignment/FontPanel.tsx`
    - `pdf-question-extractor-ai-main/src/components/assignment/SampleFontDialog.tsx`
    - `pdf-question-extractor-ai-main/src/lib/handwriting/pasteHtml.ts`
    - `pdf-question-extractor-ai-main/src/lib/handwriting/sampleToFont.ts`
  - **Target Rust files:** `crates/pdf-studio-web/src/tools/assignment_maker.rs` + new `crates/pdf-studio-web/src/tools/sample_font.rs` (remember to re-add `pub mod sample_font;` to `crates/pdf-studio-web/src/tools/mod.rs`).
  - **Exact sub-items to implement:**
    1. **Canvas persistence (`assignment_maker.rs`):** Replace `move || match doc.get() { None => ..., Some(document) => ... }` with a boolean `has_doc = Memo::new(move |_| doc.with(|d| d.is_some()))` + `<For each=move || 0..page_count.get() key=|idx| *idx ...>` so `<HandwritingPageArticle>` and its `<canvas>` never unmount/flash on keystrokes, slider drags, or arrangement edits.
    2. **`TextArrangeLayer` pointer dragging (`assignment_maker.rs`):** Port pointer-down / pointer-move / pointer-up drag handles for lines (`LineOffset`), words (`WordOffset`), and page-wide text (`pageTextOffset`) with `snap_to_lines` vertical step quantization (`fontSize * lineSpacing * 0.5`), Shift+click multi-line selection, and per-selection reset buttons.
    3. **Placed Diagram interactive gestures & toolbar (`assignment_maker.rs`):** Port pointer drag-to-move (`x_mm`, `y_mm` clamped to `A4_W_MM` / `A4_H_MM`), bottom-right corner resize handle (`w_mm`, `h_mm` preserving aspect ratio), pure-Rust ink-color tint toggle (`Droplet` `"Ink"` recoloring dark diagram pixels to active ink color while keeping paper white transparent), and opacity slider (`0.2..=1.0`).
    4. **Draggable page-number hotspot & page header chips (`assignment_maker.rs`):** Add `am-pnum-hotspot` pointer drag updating `pageNumberOffsets[pageIndex]` (plus double-click reset when `page_num_custom`) and header status chips (`paperLabel`, `Custom layout`, `Adjusted`, `Locked look`).
    5. **Rich Clipboard HTML paste (`pasteHtml.ts` -> pure Rust in `assignment_maker.rs`):** Intercept `on:paste` on the source `<textarea>`; parse `text/html` via `web_sys::DomParser` (`SupportedType::TextHtml`) converting headings (`#`..`####`), bold/italic/underline/strike, nested lists, KaTeX/MathJax annotations (`$...$` / `$$...$$`), `<pre>/<code>`, `<blockquote>`, and `<table>` Markdown pipes, inserting cleanly at cursor selection and syncing `doc`.
    6. **Handwriting Sample-to-Font (`sample_font.rs` + button in `FontPanel`):**
       - Add `"Make a font from a handwriting sample"` button (`IconKind::WandSparkles`) in `FontPanel` opening `SampleFontDialog`.
       - Implement pure-Rust image decoding + Otsu thresholding + connected-component row & character box segmentation (`detectSampleGlyphs` parity).
       - Wire `"Auto-read with AI"` (`POST /api/transcribe-handwriting` with `GEMINI_KEY_HEADER` from `crate::storage::get_gemini_api_key()`) + manual character label editing, box click selection, `"Merge with next"` (`IconKind::Merge`), `"Split in half"` (`IconKind::Scissors`), `"Delete box"`, and `"Re-detect boxes"`.
       - Implement pure-Rust glyph contour vectorization + binary TrueType/OpenType SFNT font builder (`cmap`, `glyf`, `head`, `hhea`, `hmtx`, `loca`, `maxp`, `name`, `OS/2`, `post`), register via browser `FontFace` + `StoredCustomFont` (`save_custom_font`), auto-select in active document, and support `.ttf` download.

- [ ] **Task 4 — Complete LaTeX Studio Auto-Repair Trigger, Stop Control & Question Extractor Fixes**
  - **Reference files:**
    - `pdf-question-extractor-ai-main/src/components/LaTeXStudio.tsx`
    - `pdf-question-extractor-ai-main/src/components/latex/LaTeXRepairAssistant.tsx`
    - `pdf-question-extractor-ai-main/src/components/QuestionCard.tsx`
    - `pdf-question-extractor-ai-main/src/lib/cropper.ts`
  - **Target Rust files:** `crates/pdf-studio-web/src/tools/latex_studio.rs` and `crates/pdf-studio-web/src/tools/question_extractor.rs`.
  - **Exact sub-items to implement:**
    1. In `latex_studio.rs`: When compile fails with fatal TeX errors and `auto_repair.get_untracked()` (`get_latex_auto_repair()`) is `true`, automatically open the Repair Assistant drawer and trigger the repair loop (guarded per compile error hash so it doesn't loop infinitely on identical source).
    2. Add `"Stop repair"` cancellation signal (`AbortController` / `RwSignal<bool>`) inside `LaTeXRepairAssistant` while repair iterations are running, plus live `LATEX_AUTOCOMPILE_EVENT` sync when Settings changes.
    3. In `question_extractor.rs`: Delay `Url::revoke_object_url(&url)` by `4000ms` via `gloo_timers::callback::Timeout` in `download_bytes` so Safari/Firefox/Chrome never cancel multi-file or PDF downloads prematurely, and verify single-question PDF/PNG export parity.

- [ ] **Task 5 — Final Verification, Browser Testing & Cleanup**
  - Run `RUSTFLAGS="-D warnings" cargo check --workspace`, `RUSTFLAGS="-D warnings" cargo check -p pdf-studio-web --target wasm32-unknown-unknown`, `cargo test --workspace`, and `cargo xtask build`.
  - Start server, expose port, and verify CamScanner filters/sliders, Assignment Maker canvas/dragging/paste/sample-font, LaTeX Studio auto-repair, and Question Extractor in headless browser (`agent-browser`).
  - **IMPORTANT FINAL RULE:** Once ALL tasks above are 100% completed and verified, **delete `RUST_MIGRATION_CONTINUATION.md`** (and remove `pdf-question-extractor-ai-main/` if no longer needed, or keep per user preference) so no leftover todo/continuation file remains, commit & push, and tell the user what manual GitHub PR merge / Vercel deploy step remains.

---

## How to Resume in a New Account

Paste this prompt after connecting `sieixjd8291/pdf-question-extractor-ai` (either on branch `v0/full-feature-parity-rust`, or on `rust-branch` after merging the PR from `v0/full-feature-parity-rust`):

> Read `RUST_MIGRATION_CONTINUATION.md` in the repository root and continue from **Task 3** through **Task 5**, comparing every detail against the extracted reference folder `pdf-question-extractor-ai-main/` so all remaining features work 100% identically in pure Rust. Follow all credit/continuation rules in `RUST_MIGRATION_CONTINUATION.md`, and delete `RUST_MIGRATION_CONTINUATION.md` only once 100% of tasks are finished and verified.
