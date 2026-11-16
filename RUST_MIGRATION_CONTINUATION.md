# Pure-Rust WebApp Rebuild — Master Architecture, Todo Checklist & Continuation Handoff

> **Repository:** `sieixjd8291/pdf-question-extractor-ai`
> **Base Branch:** `rust-branch` | **Active Working Branch:** `v0/rust-rebuild`
>
> **4 Non-Negotiable Guardrails Enforced Across Every Crate:**
> 1. **Zero malware / trojans / backdoors / unsafe shell execution** — strict LaTeX `\write18` & shell-escape macro blocking, parameterized API payloads, pure-Rust `rustls` TLS (zero OpenSSL C bindings), zero telemetry or unauthorized calls.
> 2. **100% Vercel WebApp Architecture (NOT a native desktop app)** — deploys on Vercel via **Vercel Official Rust Serverless Functions** (`api/rs_router.rs` + `crates/pdf-studio-vercel/api/rs_router.rs` using official `vercel_runtime` v2 + Axum) + **Browser WebAssembly (`wasm32-unknown-unknown`)** (`crates/pdf-studio-web` built via Trunk into `dist/`).
> 3. **100% Pure Rust, Properly Optimized (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`) & Bug-Free** — verified via `RUSTFLAGS="-D warnings" cargo check --target wasm32-unknown-unknown -p pdf-studio-web` and `RUSTFLAGS="-D warnings" cargo test --workspace --exclude pdf-studio-web` (26/26 passing) with **0 errors and 0 warnings**.
> 4. **DO NOT CHANGE THE UI OR MAIN FUNCTIONALITY AT ALL** — preserves 100% of `src/index.css` + `src/ui.css` + `src/components/LaTeXRepairAssistant.css` + `src/components/assignment/assignment.css` design tokens, CSS classes, dark/light/system theme behavior, keyboard shortcuts, Supabase Auth + Cloud Workspace Sync, and all 5 studio workflows (`book-mapper`, `question-extractor`, `latex-studio`, `cam-scanner`, `assignment-maker`).

---

## Live Todo & Milestone Progress Tracker

- [x] **Milestone 1 — Unified Cargo Workspace & Continuation Architecture (`/Cargo.toml`)**
- [x] **Milestone 2 — 100% Pure-Rust Backend API, SSE Streaming & Orientation Engine (`pdf-studio-api`, `pdf-studio-orient`, `pdf-studio-server`, `pdf-studio-vercel`)**
- [x] **Milestone 3 — 100% Pure-Rust Browser CV, Cam Scanner, Edge Detector, Handwriting, Workspace Sync & PDF/DOCX/ZIP Export Engines (`pdf-studio-cv`, `pdf-studio-export`, `pdf-studio-core`, `handwriting-engine`)**
- [x] **Milestone 4 — Leptos 0.7 CSR WASM App Shell, Theme, Supabase Auth/Cloud Sync, Archive Importer & Dashboard (`crates/pdf-studio-web`)**
  - [x] `crates/pdf-studio-core/src/workspace.rs`: Full immutable workspace tree operations.
  - [x] `crates/pdf-studio-core/src/archive_import.rs`: Pure-Rust PKZIP (Stored + Deflate) & TAR / TAR.GZ / TGZ reader (`extract_zip_archive_bytes`, `extract_tar_archive_bytes`, `analyze_extracted_files`, `integrate_imported_files`) — zero JSZip needed.
  - [x] `crates/pdf-studio-web/src/theme.rs` & `src/storage.rs`: Light/Dark/System theme sync (`pdf-studio-theme`), `ExtractionSettings` persistence, Gemini API key storage + live `/v1beta/models?pageSize=1` validator, legacy v1/v2 workspace localStorage migrator, in-app WebView detector, local activity log.
  - [x] `crates/pdf-studio-web/src/supabase.rs`: Pure-Rust WASM Supabase GoTrue Auth (`sign_in_with_email`, `start_otp_sign_up`, `send_password_reset`, `sign_in_with_google`, `#access_token` hash callback parser, `sign_out`, `delete_account`), PostgREST (`workspace_manifests`, `activity_events`), gzipped Storage (`workspace-files/{uid}/{fileId}` with legacy `workspace_files` auto-migration), and multi-tab `BroadcastChannel("pdf_studio_workspace_channel")` live sync.
  - [x] `crates/pdf-studio-web/src/components/*`: 1:1 CSS-class-preserving Leptos 0.7 ports of `Header`, `Dashboard`, `AuthModal`, `UserProfile`, `SettingsModal` (all 5 tabs), `ImportWorkspaceModal`, `OfflineBanner` + `OfflineIndicator`, `ToastRegion`, `Modal`, `ConfirmDialog`, and root `App` (`src/app.rs`).
- [x] **Milestone 5 — Question Extractor, Book Chapter Mapper & LaTeX Studio WASM UI (`crates/pdf-studio-web/src/tools/`)**
  - [x] `crates/pdf-studio-web/src/pdf_interop.rs`: Minimal `wasm-bindgen` `pdfjs-dist` bridge (`openDocument`, `renderPageToCanvas`, `renderPagePngBytes`, `extractPageText`) feeding RGBA pixels + text items directly into pure-Rust WASM engines.
  - [x] `crates/pdf-studio-web/src/tools/upload_dropzone.rs`: 1:1 port of `UploadDropzone.tsx` + `ProcessingProgress.tsx`.
  - [x] `crates/pdf-studio-web/src/tools/question_extractor.rs`: 1:1 port of `QuestionExtractorView`, `QuestionCard`, `BoundingBoxEditor`, `CropMagnifier`, `FullscreenModal`, hybrid AI + deterministic `pdf_studio_core::question_detector` pipeline, `pdf_studio_orient` auto-rotation, and `pdf_studio_export` PNG/JPG/PDF/ZIP downloads.
  - [x] `crates/pdf-studio-web/src/tools/book_mapper.rs`: 1:1 port of `BookChapterMapperView.tsx` + chapter PDF splitter wired to `pdf_studio_core::book_pagination` + `pdf_studio_export::pdf_writer` (including bookmarks & ZIP batch export).
  - [x] `crates/pdf-studio-web/src/tools/latex_studio.rs`: 1:1 port of `LaTeXStudio.tsx`, `LaTeXPdfViewer`, and `LaTeXRepairAssistant` wired to `/api/latex-compile`, `/api/latex-repair`, pure-Rust `pdf_studio_core::latex_rule_repair` offline quick-fix, and cloud workspace sync.
- [x] **Milestone 6a — Cam Scanner WASM UI (`crates/pdf-studio-web/src/tools/cam_scanner.rs`)**
  - [x] 1:1 CSS-preserving Leptos 0.7 port of `CamScanner.tsx`, `CompressDialog.tsx`, `ScannerProgressBubble.tsx`, and `src/components/scanner/*` (~3,700 lines of pure Rust WASM).
  - [x] Live WebRTC `getUserMedia` camera capture + multi-file image/PDF import, 8-handle quad cropper with corner loupe magnifier, `detect_document_quad_rgba`, `warp_quad_rgba`, `warp_curved_spread_rgba`, 5 real-time scan filters, `PaperModel` stain eraser, drag-reorder page rail, binary-search `CompressDialog`, and PDF / JPG / PNG / PKZIP export via `pdf_studio_export`.
  - [x] Wired directly into `crates/pdf-studio-web/src/app.rs` (`AppMode::CamScanner`).
- [x] **Milestone 6b-1 — Assignment Maker WASM UI (`crates/pdf-studio-web/src/tools/assignment_maker.rs`)**
  - [x] 1:1 CSS-preserving Leptos 0.7 port of `AssignmentMaker.tsx`, `QuickBar.tsx`, `PaperPicker.tsx`, `PageCanvas.tsx`, `TextArrangeLayer.tsx`, `TextPanel.tsx`, `MistakePanel.tsx`, `FontPanel.tsx`, `PenPanel.tsx`, `StylePanel.tsx`, `LayoutPanel.tsx`, `RealismPanel.tsx`, `ExportPanel.tsx`, `MobileTabs.tsx`, `RenameAssignment.tsx`, and per-page dialogs.
  - [x] Linked directly to `handwriting_engine` (`text::prepare`, `layout::run`, `paper::render`, `filters::ink_texture`, `filters::photo_filter`): all 68+ builtin handwriting fonts + `.ttf`/`.otf` custom font upload via `FontFace` API + dual-font mixing, all 4 pen physics specs (`Ball Point`, `Gel Pen`, `Ink Pen`, `Pencil`) + 18 ink presets + custom ink color, all 10 procedural Rust paper templates + 2 calibrated stock paper photos + custom page photo upload, auto-mistakes (`cross-out`, `caret`, `overwrite` with live correction counts), line/word/page arrange blocks with keyboard arrow nudging, diagram image placement, coalesced 120-step undo/redo + `localStorage["assignment-maker-draft-v1"]` persistence, and multi-page **PDF / DOCX / JPG / PNG / PKZIP** export via `pdf_studio_export`.
  - [x] Exported `pub mod assignment_maker;` in `crates/pdf-studio-web/src/tools/mod.rs` and mounted `<AssignmentMaker />` in `crates/pdf-studio-web/src/app.rs` (`AppMode::AssignmentMaker`).
- [x] **Milestone 6b-2 (FINAL CUTOVER COMPLETE) — Trunk WASM Entrypoint + `vercel.json` Cutover & Live Browser Verification**
  - [x] Added idempotent `#[wasm_bindgen(start)]` `mount_wasm_app()` entrypoint in `crates/pdf-studio-web/src/lib.rs` + `src/main.rs` (`leptos::mount::mount_to_body(app::App)`).
  - [x] Configured `crates/pdf-studio-web/index.html` + `crates/pdf-studio-web/Trunk.toml` outputting directly to `dist/`, compiling `src/index.css` + `src/ui.css` via Tailwind v4 Rust source scanner (`scripts/build-rust-wasm.mjs`) alongside `src/components/LaTeXRepairAssistant.css` and `src/components/assignment/assignment.css` without altering any CSS class or rule, copying `/favicon.svg`, `/fonts/*`, `/papers/*`, and self-hosted `/pdf-assets/*` (`pdf.min.mjs`, `pdf.worker.min.mjs`, `cmaps`, `standard_fonts`, `wasm`), generating `/sw.js`, and exposing `window.__pdfStudioPdfBridge`.
  - [x] Added Vercel Official Rust Runtime entrypoint `api/rs_router.rs` (`[[bin]] name = "rs_router" path = "api/rs_router.rs"` in root `Cargo.toml`) backed by `crates/pdf-studio-vercel` (`crates/pdf-studio-vercel/api/rs_router.rs` + `src/lib.rs`), deleted legacy `api/index.ts`, and updated `package.json` (`dev`, `build`, `vercel-build`, `start`, `check`) + `vercel.json` so dev serves the pure-Rust Axum `pdf-studio-server` + WASM `dist/` and Vercel routes `/api/(.*)` to `/api/rs_router` (`api/rs_router.rs`).
  - [x] Verified `RUSTFLAGS="-D warnings" cargo check --target wasm32-unknown-unknown -p pdf-studio-web` and `RUSTFLAGS="-D warnings" cargo test --workspace --exclude pdf-studio-web` (26/26 passing, 0 errors, 0 warnings), built production fat-LTO WASM + server binaries, and verified all 5 Studio Tools (`QuestionExtractorView`, `BookChapterMapperView`, `LaTeXStudio`, `CamScanner`, `AssignmentMaker`) + Dashboard + Theme + Settings + `/api/health` (`"runtime": "rust"`) live in `agent-browser`.

---

## Completed Pure-Rust Workspace Architecture (All Milestones 100% Complete)

1. **`rust/handwriting-engine` (`wasm32` + `rlib`)** — 6/6 tests passing
2. **`crates/pdf-studio-core` (`wasm32` + `rlib`)** — 10/10 tests passing (`types`, `email_validation`, `latex_repair`, `latex_rule_repair`, `workspace`, `book_pagination`, `archive_import`, `question_detector`)
3. **`crates/pdf-studio-orient` (`wasm32` + `rlib`)** — 1/1 4-cardinal-angle orientation test passing
4. **`crates/pdf-studio-cv` (`wasm32` + `rlib`)** — 4/4 scanner filter, warp, stain eraser & edge detector tests passing
5. **`crates/pdf-studio-export` (`wasm32` + `rlib`)** — 3/3 PDF-1.4, PKZIP & ECMA-376 DOCX tests passing
6. **`crates/pdf-studio-api` (Axum Router `rlib`)** — 2/2 integration & multi-provider failover tests passing
7. **`crates/pdf-studio-server` (Standalone Axum Binary)** — serves `/api/*` + static WASM SPA from `dist/` (`npm run dev` / `npm start`)
8. **`crates/pdf-studio-vercel` + `api/rs_router.rs` (Vercel Official Rust Serverless Function)** — `vercel_runtime` v2 + Axum with baseline security headers
9. **`crates/pdf-studio-web` (Leptos 0.7 CSR WASM Frontend)** — compiled via Trunk into `dist/` (`npm run vercel-build`), serving Dashboard, Supabase Auth & Cloud Sync, Settings, Question Extractor, Book Chapter Mapper, LaTeX Studio, Cam Scanner, and Assignment Maker with 0 errors and 0 warnings.

---

## Post-Cutover Maintenance & Continuation Prompt (For Future Sessions / Accounts)

```text
Inspect the completed 100% pure-Rust web application on branch `v0/rust-rebuild` (base branch `rust-branch` of `sieixjd8291/pdf-question-extractor-ai`). First ensure you are on the latest `v0/rust-rebuild` (`git checkout v0/rust-rebuild && git pull origin v0/rust-rebuild`), then read `RUST_MIGRATION_CONTINUATION.md`, `Cargo.toml`, `vercel.json`, and `package.json`.

All milestones (Milestones 1 through 6b-2) are 100% complete:
- Frontend: Pure-Rust Leptos 0.7 WASM (`crates/pdf-studio-web`) built via `scripts/build-rust-wasm.mjs` + Trunk into `dist/`.
- Backend: Pure-Rust Axum API (`crates/pdf-studio-api`) running locally via `crates/pdf-studio-server` (`npm run dev`) and on Vercel via `api/rs_router.rs` + `crates/pdf-studio-vercel` (`vercel_runtime` v2).
- Verification command: `export PATH="$HOME/.cargo/bin:$PATH" && RUSTFLAGS="-D warnings" cargo check --target wasm32-unknown-unknown -p pdf-studio-web && RUSTFLAGS="-D warnings" cargo test --workspace --exclude pdf-studio-web` (26/26 tests passing, 0 errors, 0 warnings).

Keep all 4 strict guardrails intact (zero unsafe shell/telemetry, 100% Vercel WebApp architecture, fat-LTO warning-free Rust, and 100% UI/CSS parity) for any future feature work or PR merge into `rust-branch`.
```
