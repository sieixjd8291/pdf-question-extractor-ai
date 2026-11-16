# Pure-Rust WebApp Rebuild — Master Architecture & Continuation Handoff

> **Repository:** `sieixjd8291/pdf-question-extractor-ai`
> **Base Branch:** `rust-branch` | **Active Working Branch:** `v0/rust-rebuild`
>
> **4 Non-Negotiable Guardrails Enforced Across Every Crate:**
> 1. **Zero malware / trojans / backdoors / unsafe shell execution** — strict LaTeX `\write18` & shell-escape macro blocking, parameterized API payloads, pure-Rust `rustls` TLS (zero OpenSSL C bindings), zero telemetry or unauthorized calls.
> 2. **100% Vercel WebApp Architecture (NOT a native desktop app)** — deploys on Vercel via **Vercel Rust Serverless Functions** (`crates/pdf-studio-vercel/api/rs_router.rs` using official `vercel_runtime`) + **Browser WebAssembly (`wasm32-unknown-unknown`)**.
> 3. **100% Pure Rust, Properly Optimized (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`) & Bug-Free** — verified via `cargo test --workspace` and `cargo build --release --target wasm32-unknown-unknown` with **0 errors and 0 warnings**.
> 4. **DO NOT CHANGE THE UI OR MAIN FUNCTIONALITY AT ALL** — preserve 100% of `src/index.css` + `src/ui.css` + `src/components/LaTeXRepairAssistant.css` + `src/components/assignment/assignment.css` design tokens, CSS classes, dark/light/system theme behavior, keyboard shortcuts, Supabase Auth + Cloud Workspace Sync, and all 5 studio workflows (`book-mapper`, `question-extractor`, `latex-studio`, `cam-scanner`, `assignment-maker`).

---

## Phase Progress Summary

- **[DONE] Milestone 1 — Unified Cargo Workspace & Continuation Architecture (`/Cargo.toml`)**
- **[DONE] Milestone 2 — 100% Pure-Rust Backend API, SSE Streaming & Orientation Engine (`pdf-studio-api`, `pdf-studio-orient`, `pdf-studio-server`, `pdf-studio-vercel`)**
- **[DONE] Milestone 3 — 100% Pure-Rust Browser CV, Cam Scanner, Edge Detector, Handwriting, Workspace Sync & PDF/DOCX/ZIP Export Engines (`pdf-studio-cv`, `pdf-studio-export`, `pdf-studio-core`, `handwriting-engine`)**
- **[IN PROGRESS -> NEXT] Milestone 4 — Leptos 0.7 CSR WASM App Shell, Auth, Cloud Sync & Dashboard (`crates/pdf-studio-web`)**
- **[TODO] Milestone 5 — Port Question Extractor, Book Chapter Mapper & LaTeX Studio UI to Leptos WASM**
- **[TODO] Milestone 6 — Port Cam Scanner & Assignment Maker UI to Leptos WASM + Final `vercel.json` Cutover**

---

## Completed Pure-Rust Crates (8 Crates — 24/24 Unit & Integration Tests Passing, 0 Warnings)

1. **`rust/handwriting-engine` (`wasm32` + `rlib`)** — 6/6 tests passing
   - Pure-Rust cursive handwriting layout, glyph stroke generation, natural baseline jitter, word wrapping, pagination, and realistic cross-out/caret/overwrite mistake simulation.
2. **`crates/pdf-studio-core` (`wasm32` + `rlib`)** — 8/8 tests passing
   - `types.rs`: Exact `camelCase` serde models matching `src/types.ts` (`AppMode`, `ActivityEntry`, `BookChapter`, `BookMappingResult`, `QuestionDetection`, `PageData`, `ExtractionSettings`).
   - `email_validation.rs`: Exact port of `src/lib/emailValidation.ts` (trusted providers + `.edu` / `.ac.*` academic domains + disposable domain blocker).
   - `latex_repair.rs`: Exact port of `src/lib/latexRepair.ts` (line-anchored surgical `SEARCH/REPLACE` applicator + `\write18` shell-escape security blocker).
   - `latex_rule_repair.rs`: Exact port of `server/latexRuleRepair.ts` (instant deterministic offline LaTeX error fixer, 18+ `\usepackage` auto-injectors, bounded prompt windowing).
   - `workspace.rs`: Exact port of `src/lib/latexProjects.ts`, `src/lib/workspaceCloudSync.ts` (tombstone-aware LWW CRDT merge + manifest stripper), `src/lib/supabase.ts` URL normalizer, and `src/contexts/AuthContext.tsx::describeAuthError`.
   - `book_pagination.rs`: Exact port of `src/lib/bookPaginationEngine.ts` (chapter opener regexes, TOC dotted/numbered line parser, median printed-to-physical page offset resolver, JSON formatter).
3. **`crates/pdf-studio-orient` (`wasm32` + `rlib`)** — 1/1 4-cardinal-angle accuracy test passing
   - Replaces `server/localOrient.ts` with zero C++/libvips/`sharp` dependency: EXIF tag reader (`kamadak-exif`), Otsu binarization, union-find connected-component glyph filter, Sobel gradient anisotropy, projection variance, baseline bottom-heaviness, x-height asymmetry, header/footer layout cues, and Devanagari/Bengali Shirorekha hanging-headline discriminator.
4. **`crates/pdf-studio-cv` (`wasm32` + `rlib`)** — 4/4 tests passing
   - Replaces `src/lib/scannerFilters.ts`, `src/lib/backgroundEraser.ts`, and `src/lib/edgeDetector.ts`:
     - `filters.rs`: Huang's O(1) sliding-histogram median filter, ring-buffer monotonic deque morphological closing, 1/4-res illumination field division, `SuperScan` / `Color` / `Grayscale` / `Magic` enhancers.
     - `warp.rs`: Homography solver, bilinear 4-corner perspective warp, and 6-point hexagonal curved book-spine de-warp.
     - `eraser.rs`: Least-squares `(a*x + b*y + c)` local paper plane + deterministic paper grain synthesizer (`PaperModel`) for clean stain/mark removal and brush restoration.
     - `edge_detector.rs`: Multi-Channel Color Sobel + deterministic Mulberry32 RANSAC Directional Inward Radar + local contrast convex hull fallback + 2-page spread detector.
5. **`crates/pdf-studio-export` (`wasm32` + `rlib`)** — 3/3 tests passing
   - Replaces `jspdf`, `jszip`, and `docx`:
     - `pdf_writer.rs`: Standards-compliant `%PDF-1.4` binary builder with `DCTDecode` JPEG XObjects + PDF `/Outlines` Chapter Bookmarks.
     - `zip_writer.rs`: IEEE 802.3 CRC-32 + PKZIP archive generator.
     - `docx_writer.rs`: ECMA-376 OpenXML `.docx` Word document builder.
6. **`crates/pdf-studio-api` (Axum Router `rlib`)** — 2/2 integration tests passing
   - Complete replacement of the 2,535-line `server.ts` Express backend:
     - `GET /api/health`
     - `POST /api/analyze-page`
     - `POST /api/detect-orientation`
     - `POST /api/local-orient`
     - `POST /api/validate-crop`
     - `POST /api/map-book-chapters`
     - `POST /api/detect-chapter-title`
     - `POST /api/transcribe-handwriting`
     - `POST /api/validate-gemini-key`
     - `POST /api/latex-compile` (SHA-256 cache + local Tectonic/pdflatex/xelatex/lualatex + remote TeX Live fallback)
     - `POST /api/latex-repair` (SSE streaming multi-provider failover: Groq -> Cerebras -> OpenRouter -> Mistral -> Together -> Fireworks -> DeepSeek -> xAI -> OpenAI -> Anthropic -> Gemini)
7. **`crates/pdf-studio-server` (Standalone Binary)**
   - Runs `pdf_studio_api::build_router_with_static()` on `0.0.0.0:$PORT` for local dev & Docker.
8. **`crates/pdf-studio-vercel` (Vercel Rust Serverless Function)**
   - `api/rs_router.rs`: Bridges official `vercel_runtime` directly into `pdf_studio_api::build_api_router()`.

---

## Exact Remaining Work (Milestones 4, 5, 6)

> **Important:** The existing React app in `src/` is intentionally kept running untouched right now so the live preview remains 100% functional during incremental migration. Only cut over `index.html` + `vercel.json` in Milestone 6 once `crates/pdf-studio-web` achieves 100% visual & behavioral parity!

### Milestone 4 — `crates/pdf-studio-web` (Leptos 0.7 CSR WASM App Shell, Auth, Cloud Sync & Dashboard)
Create `crates/pdf-studio-web` (compiled with `trunk` / `wasm-bindgen` to `wasm32-unknown-unknown`, importing the exact existing `src/index.css`, `src/ui.css`, `src/components/LaTeXRepairAssistant.css`, and `src/components/assignment/assignment.css` without changing a single CSS rule):
- Port `src/theme.ts` -> `crates/pdf-studio-web/src/theme.rs` (`pdf-studio-theme` localStorage key, `data-theme` on `<html>`, `light` / `dark` / `system` cycling).
- Port `src/contexts/AuthContext.tsx` + `src/lib/supabase.ts` + `src/lib/workspaceCloudSync.ts` + `src/lib/activityTracker.ts` + `src/lib/activityCloud.ts` -> pure-Rust `web-sys::Window::fetch` calls to Supabase GoTrue (`/auth/v1/token?grant_type=password`, `/auth/v1/signup`, `/auth/v1/otp`, `/auth/v1/verify`, `/auth/v1/authorize?provider=google`, `/auth/v1/recover`), PostgREST (`/rest/v1/workspaces`, `/rest/v1/user_activities`), and Storage (`/storage/v1/object/workspace-files/...` with browser `CompressionStream('gzip')`).
- Port UI shell components 1:1 (preserving every DOM class name in `Header.tsx`, `Dashboard.tsx`, `AuthModal.tsx`, `UserProfile.tsx`, `SettingsModal.tsx`, `OfflineBanner.tsx`, `Toast.tsx`, `Modal.tsx`, `ConfirmDialog.tsx`, `ImportWorkspaceModal.tsx`).

### Milestone 5 — Port Question Extractor, Book Chapter Mapper & LaTeX Studio UI to `crates/pdf-studio-web`
- Thin `wasm-bindgen` JS interop ONLY for `pdfjs-dist` page canvas rasterization (`pdf.js` renders PDF page -> `ImageData` -> Rust WASM takes over 100% of cropping, detection, orientation, and PDF/ZIP export).
- Port `src/App.tsx` Question Extractor workflow + `UploadDropzone.tsx` + `ProcessingProgress.tsx` + `QuestionCard.tsx` + `BoundingBoxEditor.tsx` + `CropMagnifier.tsx` + `FullscreenModal.tsx`.
- Port `src/components/BookChapterMapperView.tsx` + `src/lib/chapterPdfSplitter.ts` (wired to `pdf_studio_core::book_pagination` + `pdf_studio_export::pdf_writer`).
- Port `src/components/LaTeXStudio.tsx` + `LaTeXPdfViewer.tsx` + `LaTeXRepairAssistant.tsx` (wired to `/api/latex-compile` and SSE `/api/latex-repair` + `pdf_studio_core::latex_repair`).

### Milestone 6 — Port Cam Scanner & Assignment Maker UI to `crates/pdf-studio-web` + Final Vercel Cutover
- Port `src/components/CamScanner.tsx` + `CompressDialog.tsx` + `ScannerProgressBubble.tsx` + `src/components/scanner/*` (wired directly to `pdf_studio_cv` WASM functions `detect_document_quad_rgba`, `warp_quad_rgba`, `warp_curved_spread_rgba`, `enhance_rgba_pixels`, `PaperModel`, and `pdf_studio_export::pdf_writer`).
- Port `src/components/assignment/AssignmentMaker.tsx` and all subpanels (`AdjustFields.tsx`, `ExportPanel.tsx`, `FontPanel.tsx`, `LayoutPanel.tsx`, `MistakePanel.tsx`, `MobileTabs.tsx`, `PageCanvas.tsx`, `PaperPicker.tsx`, `PenPanel.tsx`, `QuickBar.tsx`, `RealismPanel.tsx`, `RenameAssignment.tsx`, `SampleFontDialog.tsx`, `StylePanel.tsx`, `TextArrangeLayer.tsx`, `TextPanel.tsx`) wired directly to `handwriting_engine` in Rust!
- Update `vercel.json` to route `/api/(.*)` -> `/api/rs_router` (`@vercel/rust` runtime) and serve the compiled Leptos WASM SPA `dist/`, verify every screen in headless browser (`agent-browser`), and remove obsolete TypeScript files once 100% parity is confirmed.

---

## Copy-Paste Continuation Prompt (For Resuming In A New Account / New Chat)

```text
Continue rebuilding this entire web application in 100% pure Rust from branch `v0/rust-rebuild` (base branch `rust-branch`). Read `RUST_MIGRATION_CONTINUATION.md` and `Cargo.toml` first!

Remember these strict rules:
1. Do NOT inject any malware, trojan, telemetry, or unsafe shell code.
2. This is a Vercel WebApp (Vercel Rust Serverless Functions in `crates/pdf-studio-vercel` + Browser WASM in `crates/pdf-studio-web`), NOT a native desktop app.
3. Keep 100% pure, idiomatic, optimized Rust (`opt-level = 3`, fat LTO) with 0 warnings and 0 bugs (`~/.cargo/bin/cargo test --workspace`).
4. DO NOT CHANGE THE UI OR MAIN FUNCTIONALITY AT ALL — preserve every CSS class in `src/index.css` & `src/ui.css`, layout, theme toggle, modal, Supabase auth/cloud-sync flow, and studio feature 100% intact.

Milestones 1, 2, and 3 (all 8 backend, orientation, CV/CamScanner, handwriting, book pagination, workspace CRDT merge, and PDF/DOCX/ZIP export Rust crates) are already implemented and passing 24/24 tests. Pick up immediately from Milestone 4 (`crates/pdf-studio-web` Leptos CSR WASM App Shell, Auth, Cloud Sync & Dashboard), then Milestone 5 (Question Extractor, Book Chapter Mapper & LaTeX Studio UI), and Milestone 6 (Cam Scanner & Assignment Maker UI + final `vercel.json` cutover). If credits run low again, commit & push to the working branch, update `RUST_MIGRATION_CONTINUATION.md`, and print a clean continuation handoff log in chat before stopping.
```
