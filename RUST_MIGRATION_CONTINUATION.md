# Pure-Rust WebApp Rebuild — Master Architecture, Todo Checklist & Continuation Handoff

> **Repository:** `sieixjd8291/pdf-question-extractor-ai`
> **Base Branch:** `rust-branch` | **Active Working Branch:** `v0/rust-rebuild`
>
> **4 Non-Negotiable Guardrails Enforced Across Every Crate:**
> 1. **Zero malware / trojans / backdoors / unsafe shell execution** — strict LaTeX `\write18` & shell-escape macro blocking, parameterized API payloads, pure-Rust `rustls` TLS (zero OpenSSL C bindings), zero telemetry or unauthorized calls.
> 2. **100% Vercel WebApp Architecture (NOT a native desktop app)** — deploys on Vercel via **Vercel Rust Serverless Functions** (`crates/pdf-studio-vercel/api/rs_router.rs` using official `vercel_runtime`) + **Browser WebAssembly (`wasm32-unknown-unknown`)** (`crates/pdf-studio-web`).
> 3. **100% Pure Rust, Properly Optimized (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`) & Bug-Free** — verified via `cargo test --workspace --exclude pdf-studio-web` (26/26 passing) and `cargo check --target wasm32-unknown-unknown -p pdf-studio-web` with **0 errors and 0 warnings**.
> 4. **DO NOT CHANGE THE UI OR MAIN FUNCTIONALITY AT ALL** — preserve 100% of `src/index.css` + `src/ui.css` + `src/components/LaTeXRepairAssistant.css` + `src/components/assignment/assignment.css` design tokens, CSS classes, dark/light/system theme behavior, keyboard shortcuts, Supabase Auth + Cloud Workspace Sync, and all 5 studio workflows (`book-mapper`, `question-extractor`, `latex-studio`, `cam-scanner`, `assignment-maker`).

---

## Live Todo & Milestone Progress Tracker

- [x] **Milestone 1 — Unified Cargo Workspace & Continuation Architecture (`/Cargo.toml`)**
- [x] **Milestone 2 — 100% Pure-Rust Backend API, SSE Streaming & Orientation Engine (`pdf-studio-api`, `pdf-studio-orient`, `pdf-studio-server`, `pdf-studio-vercel`)**
- [x] **Milestone 3 — 100% Pure-Rust Browser CV, Cam Scanner, Edge Detector, Handwriting, Workspace Sync & PDF/DOCX/ZIP Export Engines (`pdf-studio-cv`, `pdf-studio-export`, `pdf-studio-core`, `handwriting-engine`)**
- [x] **Milestone 4 — Leptos 0.7 CSR WASM App Shell, Theme, Supabase Auth/Cloud Sync, Archive Importer & Dashboard (`crates/pdf-studio-web`)**
  - [x] `crates/pdf-studio-core/src/workspace.rs`: Full immutable workspace tree operations.
  - [x] `crates/pdf-studio-core/src/archive_import.rs`: Pure-Rust PKZIP (Stored + Deflate) & TAR / TAR.GZ / TGZ reader (`extract_zip_archive_bytes`, `extract_tar_archive_bytes`, `analyze_extracted_files`, `integrate_imported_files`) — zero JSZip needed!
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
  - [x] Live WebRTC `getUserMedia` camera capture (front/rear camera toggle, torch toggle, grid overlay, auto-shutter motion-stability detector, batch shutter counter) + multi-file image/PDF import.
  - [x] Interactive 8-handle quad cropper with corner loupe magnifier, auto edge detection (`pdf_studio_cv::edge_detector::detect_document_quad_rgba`), 90° rotation + hybrid `/api/orient-detect` / `pdf_studio_orient` auto-orientation, flat perspective warp (`warp_quad_rgba`), and curved book-spread cylinder dewarp (`warp_curved_spread_rgba`).
  - [x] 5 real-time scan filters (`Original`, `MagicColor`, `Grayscale`, `BlackAndWhite`, `EcoInk`) with live filter thumbnail strip, brightness/contrast/sharpness sliders, interactive `PaperModel` stain eraser with brush-size + undo/redo + 8x zoom/pan, pointer drag-reorder page rail/drawer, target-bytes binary-search `CompressDialog`, and multi-page PDF / JPG / PNG / PKZIP export via `pdf_studio_export`.
  - [x] Wired directly into `crates/pdf-studio-web/src/app.rs` (`AppMode::CamScanner`).
- [ ] **Milestone 6b (FINAL REMAINING STEP) — Port Assignment Maker WASM UI + Final Trunk `vercel.json` Cutover**
  - [ ] Inspect `src/components/assignment/AssignmentMaker.tsx` (and all subcomponents in `src/components/assignment/` + `src/components/assignment/assignment.css` + `rust/handwriting-engine/src/lib.rs`) and port 1:1 into `crates/pdf-studio-web/src/tools/assignment_maker.rs`, preserving every `.am-*` CSS class, paper style (lined, grid, Cornell, blank, margin rules, aged/textured paper), ink color/pen physics, realism/mistake controls, multi-page canvas preview, and PDF / DOCX / PNG / PKZIP export via `handwriting_engine` + `pdf_studio_export`.
  - [ ] Export `pub mod assignment_maker;` in `crates/pdf-studio-web/src/tools/mod.rs` and replace the `AppMode::AssignmentMaker` placeholder in `crates/pdf-studio-web/src/app.rs` with `<AssignmentMaker />` (that is the LAST remaining placeholder in `app.rs` — all other 4 tools + Dashboard + Auth + Settings + Workspace Sync are already live!).
  - [ ] Add `crates/pdf-studio-web/index.html` + `Trunk.toml` (importing `src/index.css`, `src/ui.css`, `src/components/LaTeXRepairAssistant.css`, `src/components/assignment/assignment.css` and `pdfjs-dist` worker setup) and update `package.json` / `vercel.json` so builds produce the WASM bundle into `dist/` and route `/api/(.*)` to `crates/pdf-studio-vercel/api/rs_router.rs`.
  - [ ] Verify the live WASM application across all 5 studio tools + Dashboard + Theme + Settings in `agent-browser`, ensure `cargo test --workspace --exclude pdf-studio-web && cargo check --target wasm32-unknown-unknown -p pdf-studio-web` passes with **0 errors and 0 warnings**, commit & push to `v0/rust-rebuild`, and call `SyncGit`.

---

## Completed Pure-Rust Crates (9 Crates — 26/26 Tests Passing, 0 Warnings on Native & `wasm32-unknown-unknown`)

1. **`rust/handwriting-engine` (`wasm32` + `rlib`)** — 6/6 tests passing
2. **`crates/pdf-studio-core` (`wasm32` + `rlib`)** — 10/10 tests passing (`types`, `email_validation`, `latex_repair`, `latex_rule_repair`, `workspace`, `book_pagination`, `archive_import`, `question_detector`)
3. **`crates/pdf-studio-orient` (`wasm32` + `rlib`)** — 1/1 4-cardinal-angle orientation test passing
4. **`crates/pdf-studio-cv` (`wasm32` + `rlib`)** — 4/4 scanner filter, warp, stain eraser & edge detector tests passing
5. **`crates/pdf-studio-export` (`wasm32` + `rlib`)** — 3/3 PDF-1.4, PKZIP & ECMA-376 DOCX tests passing
6. **`crates/pdf-studio-api` (Axum Router `rlib`)** — 2/2 integration & SSE multi-provider failover tests passing
7. **`crates/pdf-studio-server` (Standalone Axum Binary)** — serves API + static SPA
8. **`crates/pdf-studio-vercel` (Vercel Rust Serverless Function)** — `api/rs_router.rs` via `vercel_runtime`
9. **`crates/pdf-studio-web` (Leptos 0.7 CSR WASM Frontend)** — compiles cleanly to `wasm32-unknown-unknown` with **0 errors and 0 warnings**:
   - App Shell, Theme, Storage, Supabase Auth & Cloud Sync, Archive Importer, Dashboard, SettingsModal, ImportWorkspaceModal
   - **4 of 5 Studio Tools 100% Ported & Wired:** `QuestionExtractorView`, `BookChapterMapperView`, `LaTeXStudio`, and `CamScanner`!
   - **Only `AssignmentMaker` (`Milestone 6b`) + final Trunk/`vercel.json` cutover remain!**

> **Note on Live Preview Safety:** The existing Vite/React app in `src/` remains intact until Milestone 6b cutover so deployments stay 100% live and usable at every intermediate checkpoint.

---

## Copy-Paste Continuation Prompt (For Resuming In Another Account / New Chat)

```text
Continue and finish rebuilding this entire web application in 100% pure Rust on branch `v0/rust-rebuild` (base branch `rust-branch` of `sieixjd8291/pdf-question-extractor-ai`). First `git checkout v0/rust-rebuild && git pull origin v0/rust-rebuild` (or fetch `v0/rust-rebuild`), then read `RUST_MIGRATION_CONTINUATION.md`, `Cargo.toml`, and `crates/pdf-studio-web/src/app.rs`!

Strict non-negotiable rules:
1. Zero malware, trojans, backdoors, telemetry, or unsafe shell execution.
2. 100% Vercel WebApp architecture (Vercel Rust Serverless Functions in `crates/pdf-studio-vercel` + Browser WASM in `crates/pdf-studio-web`), NOT a native desktop app.
3. 100% pure, idiomatic, optimized Rust (`opt-level = 3`, fat LTO) verified with `export PATH="$HOME/.cargo/bin:$PATH" && cargo test --workspace --exclude pdf-studio-web && cargo check --target wasm32-unknown-unknown -p pdf-studio-web` (0 errors, 0 warnings).
4. DO NOT CHANGE THE UI OR MAIN FUNCTIONALITY AT ALL — preserve every CSS class in `src/index.css`, `src/ui.css`, `src/components/LaTeXRepairAssistant.css`, and `src/components/assignment/assignment.css`, theme behavior, keyboard shortcuts, Supabase auth/cloud-sync, and all 5 tools.

Milestones 1, 2, 3, 4, 5, and 6a are ALL complete on `v0/rust-rebuild` (26/26 tests passing, 0 errors, 0 warnings; Dashboard, Auth/Sync, Question Extractor, Book Chapter Mapper, LaTeX Studio, and Cam Scanner are all ported and wired in `crates/pdf-studio-web`).

Pick up immediately at **Milestone 6b (the final step)**:
1. Port `src/components/assignment/*` into `crates/pdf-studio-web/src/tools/assignment_maker.rs` wired directly to `handwriting_engine` + `pdf_studio_export` (PDF / DOCX / PNG / ZIP) and mount `<AssignmentMaker />` in `crates/pdf-studio-web/src/app.rs`.
2. Add Trunk WASM entrypoint (`crates/pdf-studio-web/index.html` + `Trunk.toml`) and perform the final `vercel.json` + build script cutover so the pure-Rust WASM frontend + Vercel Rust Serverless API (`crates/pdf-studio-vercel/api/rs_router.rs`) serve the entire app, then verify all 5 tools in `agent-browser`.
3. Keep `RUST_MIGRATION_CONTINUATION.md` updated, commit & push to `v0/rust-rebuild` (and call `SyncGit`), and stop cleanly before hitting any credit budget limit you are given.
```
