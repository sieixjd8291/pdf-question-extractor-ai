# Pure-Rust WebApp Rebuild — Master Architecture, Todo Checklist & Continuation Handoff

> **Repository:** `sieixjd8291/pdf-question-extractor-ai`
> **Base Branch:** `rust-branch` | **Active Working Branch:** `v0/rust-rebuild`
>
> **4 Non-Negotiable Guardrails Enforced Across Every Crate:**
> 1. **Zero malware / trojans / backdoors / unsafe shell execution** — strict LaTeX `\write18` & shell-escape macro blocking, parameterized API payloads, pure-Rust `rustls` TLS (zero OpenSSL C bindings), zero telemetry or unauthorized calls.
> 2. **100% Vercel WebApp Architecture (NOT a native desktop app)** — deploys on Vercel via **Vercel Rust Serverless Functions** (`crates/pdf-studio-vercel/api/rs_router.rs` using official `vercel_runtime`) + **Browser WebAssembly (`wasm32-unknown-unknown`)** (`crates/pdf-studio-web`).
> 3. **100% Pure Rust, Properly Optimized (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`) & Bug-Free** — verified via `RUSTFLAGS="-D warnings" cargo check --target wasm32-unknown-unknown -p pdf-studio-web` and `cargo test --workspace --exclude pdf-studio-web` (26/26 passing) with **0 errors and 0 warnings**.
> 4. **DO NOT CHANGE THE UI OR MAIN FUNCTIONALITY AT ALL** — preserve 100% of `src/index.css` + `src/ui.css` + `src/components/LaTeXRepairAssistant.css` + `src/components/assignment/assignment.css` design tokens, CSS classes, dark/light/system theme behavior, keyboard shortcuts, Supabase Auth + Cloud Workspace Sync, and all 5 studio workflows (`book-mapper`, `question-extractor`, `latex-studio`, `cam-scanner`, `assignment-maker`).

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
  - [x] `crates/pdf-studio-web/src/pdf_interop.rs`: Minimal `wasm-bindgen` `pdfjs-dist` bridge (`open_pdf_bytes`, `render_pdf_page_rgba`, `render_pdf_page_jpeg`, `extract_pdf_page_text_items`, `extract_pdf_outline`) feeding RGBA pixels + text items directly into pure-Rust WASM engines.
  - [x] `crates/pdf-studio-web/src/tools/upload_dropzone.rs`: 1:1 port of `UploadDropzone.tsx` + `ProcessingProgress.tsx`.
  - [x] `crates/pdf-studio-web/src/tools/question_extractor.rs`: 1:1 port of `QuestionExtractorView`, `QuestionCard`, `BoundingBoxEditor`, `CropMagnifier`, `FullscreenModal`, hybrid AI + deterministic `pdf_studio_core::question_detector` pipeline, `pdf_studio_orient` auto-rotation, and `pdf_studio_export` PNG/JPG/PDF/ZIP downloads.
  - [x] `crates/pdf-studio-web/src/tools/book_mapper.rs`: 1:1 port of `BookChapterMapperView.tsx` + chapter PDF splitter wired to `pdf_studio_core::book_pagination` + `pdf_studio_export::pdf_writer` (including bookmarks & ZIP batch export).
  - [x] `crates/pdf-studio-web/src/tools/latex_studio.rs`: 1:1 port of `LaTeXStudio.tsx`, `LaTeXPdfViewer`, and `LaTeXRepairAssistant` wired to `/api/latex-compile`, streaming SSE `/api/latex-repair`, pure-Rust `pdf_studio_core::latex_rule_repair` offline quick-fix, and cloud workspace sync.
- [x] **Milestone 6a — Cam Scanner WASM UI (`crates/pdf-studio-web/src/tools/cam_scanner.rs`)**
  - [x] 1:1 CSS-preserving Leptos 0.7 port of `CamScanner.tsx`, `CompressDialog.tsx`, `ScannerProgressBubble.tsx`, and `src/components/scanner/*` (~3,700 lines of pure Rust WASM).
  - [x] Live WebRTC `getUserMedia` camera capture + multi-file image/PDF import, 8-handle quad cropper with corner loupe magnifier, `detect_document_quad_rgba`, `warp_quad_rgba`, `warp_curved_spread_rgba`, 5 real-time scan filters, `PaperModel` stain eraser, drag-reorder page rail, binary-search `CompressDialog`, and PDF / JPG / PNG / PKZIP export via `pdf_studio_export`.
  - [x] Wired directly into `crates/pdf-studio-web/src/app.rs` (`AppMode::CamScanner`).
- [x] **Milestone 6b-1 — Assignment Maker WASM UI (`crates/pdf-studio-web/src/tools/assignment_maker.rs`)**
  - [x] 1:1 CSS-preserving Leptos 0.7 port of `AssignmentMaker.tsx`, `QuickBar.tsx`, `PaperPicker.tsx`, `PageCanvas.tsx`, `TextArrangeLayer.tsx`, `TextPanel.tsx`, `MistakePanel.tsx`, `FontPanel.tsx`, `PenPanel.tsx`, `StylePanel.tsx`, `LayoutPanel.tsx`, `RealismPanel.tsx`, `ExportPanel.tsx`, `MobileTabs.tsx`, `RenameAssignment.tsx`, and per-page dialogs.
  - [x] Linked directly to `handwriting_engine` (`text::prepare`, `layout::run`, `paper::render`, `filters::ink_texture`, `filters::photo_filter`): all 68+ builtin handwriting fonts + `.ttf`/`.otf` custom font upload via `FontFace` API + dual-font mixing, all 4 pen physics specs (`Ball Point`, `Gel Pen`, `Ink Pen`, `Pencil`) + 18 ink presets + custom ink color, all 10 procedural Rust paper templates + 2 calibrated stock paper photos + custom page photo upload, auto-mistakes (`cross-out`, `caret`, `overwrite` with live correction counts), line/word/page arrange blocks with keyboard arrow nudging, diagram image placement, coalesced 120-step undo/redo + `localStorage["assignment-maker-draft-v1"]` persistence, and multi-page **PDF / DOCX / JPG / PNG / PKZIP** export via `pdf_studio_export`.
  - [x] Exported `pub mod assignment_maker;` in `crates/pdf-studio-web/src/tools/mod.rs` and mounted `<AssignmentMaker />` in `crates/pdf-studio-web/src/app.rs` (`AppMode::AssignmentMaker`) — **ALL 5 STUDIO TOOLS ARE NOW 100% PORTED AND LIVE IN `app.rs` (zero placeholders remaining)!**
  - [x] Verified with `RUSTFLAGS="-D warnings" cargo check --target wasm32-unknown-unknown -p pdf-studio-web` (0 errors, 0 warnings) and `cargo test --workspace --exclude pdf-studio-web` (26/26 tests passing).
- [ ] **Milestone 6b-2 (FINAL CUTOVER STEP) — Trunk WASM Entrypoint + `vercel.json` Cutover & Live Browser Verification**
  - [ ] Add `#[wasm_bindgen(start)]` mount entrypoint in `crates/pdf-studio-web/src/lib.rs` (or `src/main.rs`), create `crates/pdf-studio-web/index.html` + `Trunk.toml` importing `src/index.css`, `src/ui.css`, `src/components/LaTeXRepairAssistant.css`, `src/components/assignment/assignment.css`, static `public/` assets (`/papers/*`, `/fonts/*`), and `pdfjs-dist` worker bridge (`window.__pdfStudioPdfJs` if needed by `pdf_interop.rs`).
  - [ ] Update `package.json` + `vercel.json` so `npm run dev` / `npm run build` compiles and serves the pure-Rust WASM bundle into `dist/` and routes `/api/(.*)` to `crates/pdf-studio-vercel/api/rs_router.rs` (`vercel-rust`).
  - [ ] Verify the live WASM application across all 5 studio tools + Dashboard + Theme + Settings in `agent-browser`, ensure `RUSTFLAGS="-D warnings" cargo check --target wasm32-unknown-unknown -p pdf-studio-web && cargo test --workspace --exclude pdf-studio-web` passes with **0 errors and 0 warnings**, commit & push to `v0/rust-rebuild`, and call `SyncGit`.

---

## Completed Pure-Rust Crates (9 Crates — All 5 Studio Tools 100% Ported, 26/26 Tests Passing, 0 Warnings)

1. **`rust/handwriting-engine` (`wasm32` + `rlib`)** — 6/6 tests passing
2. **`crates/pdf-studio-core` (`wasm32` + `rlib`)** — 10/10 tests passing (`types`, `email_validation`, `latex_repair`, `latex_rule_repair`, `workspace`, `book_pagination`, `archive_import`, `question_detector`)
3. **`crates/pdf-studio-orient` (`wasm32` + `rlib`)** — 1/1 4-cardinal-angle orientation test passing
4. **`crates/pdf-studio-cv` (`wasm32` + `rlib`)** — 4/4 scanner filter, warp, stain eraser & edge detector tests passing
5. **`crates/pdf-studio-export` (`wasm32` + `rlib`)** — 3/3 PDF-1.4, PKZIP & ECMA-376 DOCX tests passing
6. **`crates/pdf-studio-api` (Axum Router `rlib`)** — 2/2 integration & SSE multi-provider failover tests passing
7. **`crates/pdf-studio-server` (Standalone Axum Binary)** — serves API + static SPA
8. **`crates/pdf-studio-vercel` (Vercel Rust Serverless Function)** — `api/rs_router.rs` via `vercel_runtime`
9. **`crates/pdf-studio-web` (Leptos 0.7 CSR WASM Frontend)** — compiles cleanly to `wasm32-unknown-unknown` with `RUSTFLAGS="-D warnings"` (**0 errors and 0 warnings**):
   - App Shell, Theme, Storage, Supabase Auth & Cloud Sync, Archive Importer, Dashboard, SettingsModal, ImportWorkspaceModal
   - **5 of 5 Studio Tools 100% Ported & Wired in `src/app.rs`:** `QuestionExtractorView`, `BookChapterMapperView`, `LaTeXStudio`, `CamScanner`, and `AssignmentMaker`!
   - **Only the final Trunk WASM entrypoint + `vercel.json` build cutover (`Milestone 6b-2`) remains!**

---

## Copy-Paste Continuation Prompt (For Resuming In Another Account / New Chat)

```text
Continue and finish the final cutover of this 100% pure-Rust web application on branch `v0/rust-rebuild` (base branch `rust-branch` of `sieixjd8291/pdf-question-extractor-ai`). First ensure you are on the latest `v0/rust-rebuild` (`git checkout v0/rust-rebuild && git pull origin v0/rust-rebuild`), then read `RUST_MIGRATION_CONTINUATION.md`, `Cargo.toml`, `crates/pdf-studio-web/src/lib.rs`, `crates/pdf-studio-web/src/pdf_interop.rs`, and `vercel.json`!

Strict non-negotiable rules:
1. Zero malware, trojans, backdoors, telemetry, or unsafe shell execution.
2. 100% Vercel WebApp architecture (Vercel Rust Serverless Functions in `crates/pdf-studio-vercel` + Browser WASM in `crates/pdf-studio-web`), NOT a native desktop app.
3. 100% pure, idiomatic, optimized Rust (`opt-level = 3`, fat LTO) verified with `export PATH="$HOME/.cargo/bin:$PATH" && RUSTFLAGS="-D warnings" cargo check --target wasm32-unknown-unknown -p pdf-studio-web && cargo test --workspace --exclude pdf-studio-web` (0 errors, 0 warnings).
4. DO NOT CHANGE THE UI OR MAIN FUNCTIONALITY AT ALL — preserve every CSS class in `src/index.css`, `src/ui.css`, `src/components/LaTeXRepairAssistant.css`, and `src/components/assignment/assignment.css`, theme behavior, keyboard shortcuts, Supabase auth/cloud-sync, and all 5 tools.

All 9 Rust crates and ALL 5 Studio Tools (`QuestionExtractorView`, `BookChapterMapperView`, `LaTeXStudio`, `CamScanner`, and `AssignmentMaker`) + Dashboard + Supabase Auth/Cloud Sync + Settings are now 100% ported and wired into `crates/pdf-studio-web/src/app.rs` (26/26 tests passing, 0 errors, 0 warnings).

Pick up immediately at **Milestone 6b-2 (the final cutover step)**:
1. Add the WASM mount entrypoint (`leptos::mount::mount_to_body(app::App)`) in `crates/pdf-studio-web`, create `crates/pdf-studio-web/index.html` + `Trunk.toml` (wiring CSS stylesheets, `public/` static assets `/papers/*` & `/fonts/*`, and the minimal `pdfjs-dist` bridge expected by `crates/pdf-studio-web/src/pdf_interop.rs`).
2. Update `package.json` and `vercel.json` so dev/build serves the pure-Rust WASM bundle in `dist/` and routes `/api/(.*)` to `crates/pdf-studio-vercel/api/rs_router.rs`.
3. Verify the live pure-Rust WASM app across all 5 tools + Dashboard + Theme + Settings in `agent-browser`, update `RUST_MIGRATION_CONTINUATION.md` marking Milestone 6b-2 `[x]`, commit & push to `v0/rust-rebuild`, and call `SyncGit`. Stop cleanly before hitting any credit budget limit you are given.
```
