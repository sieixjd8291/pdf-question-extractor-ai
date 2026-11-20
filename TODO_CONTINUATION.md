# TODO Continuation

## Goal & Exact Issue
1. **CamScanner import & export performance**: Importing multi-page documents (even a few pages or ~30 pages) in CamScanner mode is extremely slow, makes the app heavy/laggy, and crashes; exporting is also extremely slow.
2. **LaTeX Studio Workspace collapse-all button**: Add a collapsible button to the left of the `"X project(s) · Y file(s)"` status row in the LaTeX Studio Workspace sidebar (see `2.png`) that collapses (and toggles) all folders and projects at once.
3. **LaTeX `.tex` compilation reliability**: Valid `.tex` files frequently fail with compilation errors unnecessarily. Investigate and fix the LaTeX compilation pipeline/handling so valid `.tex` documents compile reliably.
4. **Gemini Flash-Lite model & LaTeX Studio AI Assistant fix**: When using a pasted Gemini API key, always target Gemini flash-lite models (specifically Gemini 3.5 flash-lite / working flash-lite with medium/high thinking as workable) so API calls run reliably, and ensure the LaTeX Studio AI Assistant fix works properly.

## Task Checklist
- [ ] Task 1: Optimize CamScanner document import and export performance to prevent lag, slowness, and crashes on multi-page documents (`crates/pdf-studio-web/src/tools/cam_scanner.rs` and any related JS/Rust helpers)
  - [ ] Sub-task 1a: Audit import (PDF/image page decoding, canvas sizing, memory retention, main-thread yielding, base64/blob handling) and optimize for low memory and fast non-blocking multi-page import
  - [ ] Sub-task 1b: Audit export (image encoding, PDF assembly, yielding/batching) and optimize for fast low-memory multi-page export
- [ ] Task 2: Add a Collapse All / Expand All button in the LaTeX Studio Workspace sidebar to the left of the `"project(s) · file(s)"` summary row
- [ ] Task 3: Investigate and fix unnecessary LaTeX `.tex` compilation errors for valid documents
- [ ] Task 4: Update Gemini model selection to always use Gemini 3.5 flash-lite (medium/high thinking as workable) and ensure LaTeX Studio AI Assistant fix works properly

## Changes & Verification
- Partial Task 1 edits: `crates/pdf-studio-web/index.html` (`renderPagePngBytes` supports render-size cap and canvas cleanup); `crates/pdf-studio-web/src/pdf_interop.rs` (capped-render bridge); `crates/pdf-studio-web/src/tools/cam_scanner.rs` (lower-memory page rendering helper; preserve existing `auto_orient_image_bytes` import). Not yet wired into PDF import/export loops or validated; Tasks 1–4 remain pending.
- Next: finish wiring capped rendering and export reuse, then address remaining tasks in order; run one fast check after edits.
- Latest check: none (not run).
