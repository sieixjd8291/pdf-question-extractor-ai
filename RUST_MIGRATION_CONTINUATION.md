# Pure-Rust WebApp Rebuild — Master Architecture, Todo Checklist & Continuation Handoff

> **Repository:** `sieixjd8291/pdf-question-extractor-ai`
> **Base Branch:** `rust-branch` | **Active Working Branch:** `v0/rust-rebuild`
>
> **4 Non-Negotiable Guardrails Enforced Across Every Crate:**
> 1. **Zero malware / trojans / backdoors / unsafe shell execution** — strict LaTeX `\write18` & shell-escape macro blocking, parameterized API payloads, pure-Rust `rustls` TLS (zero OpenSSL C bindings), zero telemetry or unauthorized calls.
> 2. **100% Vercel WebApp Architecture (NOT a native desktop app)** — deploys on Vercel via **Vercel Rust Serverless Functions** (`crates/pdf-studio-vercel/api/rs_router.rs` using official `vercel_runtime`) + **Browser WebAssembly (`wasm32-unknown-unknown`)** (`crates/pdf-studio-web`).
> 3. **100% Pure Rust, Properly Optimized (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`) & Bug-Free** — verified via `cargo test --workspace` and `cargo check --target wasm32-unknown-unknown -p pdf-studio-web` with **0 errors and 0 warnings**.
> 4. **DO NOT CHANGE THE UI OR MAIN FUNCTIONALITY AT ALL** — preserve 100% of `src/index.css` + `src/ui.css` + `src/components/LaTeXRepairAssistant.css` + `src/components/assignment/assignment.css` design tokens, CSS classes, dark/light/system theme behavior, keyboard shortcuts, Supabase Auth + Cloud Workspace Sync, and all 5 studio workflows (`book-mapper`, `question-extractor`, `latex-studio`, `cam-scanner`, `assignment-maker`).

---

## Live Todo & Milestone Progress Tracker

- [x] **Milestone 1 — Unified Cargo Workspace & Continuation Architecture (`/Cargo.toml`)**
- [x] **Milestone 2 — 100% Pure-Rust Backend API, SSE Streaming & Orientation Engine (`pdf-studio-api`, `pdf-studio-orient`, `pdf-studio-server`, `pdf-studio-vercel`)**
- [x] **Milestone 3 — 100% Pure-Rust Browser CV, Cam Scanner, Edge Detector, Handwriting, Workspace Sync & PDF/DOCX/ZIP Export Engines (`pdf-studio-cv`, `pdf-studio-export`, `pdf-studio-core`, `handwriting-engine`)**
- [x] **Milestone 4 — Leptos 0.7 CSR WASM App Shell, Theme, Supabase Auth/Cloud Sync, Archive Importer & Dashboard (`crates/pdf-studio-web`)**
  - [x] `crates/pdf-studio-core/src/workspace.rs`: Full immutable workspace tree operations (`find_project`, `find_file_location`, `first_file_id`, `is_default_fresh_workspace`, `fresh_workspace_with_seed`, `add_folder`, `add_project`, `add_file`, `update_file_content`, `rename_tree_node`, `remove_tree_node`, `move_project`, `rebuild_tree_from_manifest`, `prune_tombstones`, `relative_time_label`).
  - [x] `crates/pdf-studio-core/src/archive_import.rs`: Pure-Rust PKZIP (Stored + Deflate) & TAR / TAR.GZ / TGZ reader (`extract_zip_archive_bytes`, `extract_tar_archive_bytes`, `analyze_extracted_files`, `integrate_imported_files`) — zero JSZip needed!
  - [x] `crates/pdf-studio-web/src/theme.rs` & `src/storage.rs`: Light/Dark/System theme sync (`pdf-studio-theme`), `ExtractionSettings` persistence, Gemini API key storage + live `/v1beta/models?pageSize=1` validator, legacy v1/v2 workspace localStorage migrator, in-app WebView detector, local activity log.
  - [x] `crates/pdf-studio-web/src/supabase.rs`: Pure-Rust WASM Supabase GoTrue Auth (`sign_in_with_email`, `start_otp_sign_up`, `send_password_reset`, `sign_in_with_google`, `#access_token` hash callback parser, `sign_out`, `delete_account`), PostgREST (`workspace_manifests`, `activity_events`), gzipped Storage (`workspace-files/{uid}/{fileId}` with legacy `workspace_files` auto-migration), and multi-tab `BroadcastChannel("pdf_studio_workspace_channel")` live sync.
  - [x] `crates/pdf-studio-web/src/components/*`: 1:1 CSS-class-preserving Leptos 0.7 ports of `Header`, `Dashboard`, `AuthModal`, `UserProfile`, `SettingsModal` (all 5 tabs), `ImportWorkspaceModal`, `OfflineBanner` + `OfflineIndicator`, `ToastRegion`, `Modal`, `ConfirmDialog`, and root `App` (`src/app.rs`).
- [ ] **Milestone 5 (NEXT) — Port Question Extractor, Book Chapter Mapper & LaTeX Studio UI to `crates/pdf-studio-web`**
  - [ ] Add thin `wasm-bindgen` JS interop module (`crates/pdf-studio-web/src/pdf_interop.rs`) ONLY for `pdfjs-dist` PDF page rasterization + text-layer extraction (browser PDF decoding -> RGBA pixels + text items -> 100% Rust WASM pipeline).
  - [ ] Port Question Extractor UI (`UploadDropzone.tsx`, `ProcessingProgress.tsx`, `QuestionCard.tsx`, `BoundingBoxEditor.tsx`, `CropMagnifier.tsx`, `FullscreenModal.tsx`, `src/lib/documentQuestionDetector.ts` + `src/lib/cropper.ts` -> `crates/pdf-studio-web/src/tools/question_extractor.rs`) wired to `pdf_studio_orient` + `pdf_studio_export`.
  - [ ] Port Book Chapter Mapper UI (`BookChapterMapperView.tsx` + `src/lib/chapterPdfSplitter.ts` -> `crates/pdf-studio-web/src/tools/book_mapper.rs`) wired to `pdf_studio_core::book_pagination` + `pdf_studio_export::pdf_writer`.
  - [ ] Port LaTeX Studio UI (`LaTeXStudio.tsx`, `LaTeXPdfViewer.tsx`, `LaTeXRepairAssistant.tsx` -> `crates/pdf-studio-web/src/tools/latex_studio.rs`) wired to `/api/latex-compile`, SSE `/api/latex-repair`, and `pdf_studio_core::latex_repair` + `latex_rule_repair`.
- [ ] **Milestone 6 — Port Cam Scanner & Assignment Maker UI to `crates/pdf-studio-web` + Final `vercel.json` Cutover**
  - [ ] Port Cam Scanner UI (`CamScanner.tsx`, `CompressDialog.tsx`, `ScannerProgressBubble.tsx`, `src/components/scanner/*` -> `crates/pdf-studio-web/src/tools/cam_scanner.rs`) wired directly to `pdf_studio_cv` (`detect_document_quad_rgba`, `warp_quad_rgba`, `warp_curved_spread_rgba`, `enhance_rgba_pixels`, `PaperModel`) and `pdf_studio_export`.
  - [ ] Port Assignment Maker UI (`src/components/assignment/AssignmentMaker.tsx` + all subpanels -> `crates/pdf-studio-web/src/tools/assignment_maker.rs`) wired directly to `handwriting_engine` + `pdf_studio_export` (PDF / DOCX / PNG / ZIP).
  - [ ] Update `vercel.json` + build scripts so Trunk builds `crates/pdf-studio-web` into `dist/` (importing `src/index.css`, `src/ui.css`, `src/components/LaTeXRepairAssistant.css`, `src/components/assignment/assignment.css`) and `/api/(.*)` routes to `crates/pdf-studio-vercel/api/rs_router.rs`, verify all 5 tools in `agent-browser`, and clean up superseded TypeScript files once 100% parity is verified.

---

## Completed Pure-Rust Crates (9 Crates — 25/25 Tests Passing, 0 Warnings on Native & `wasm32-unknown-unknown`)

1. **`rust/handwriting-engine` (`wasm32` + `rlib`)** — 6/6 tests passing
2. **`crates/pdf-studio-core` (`wasm32` + `rlib`)** — 9/9 tests passing (`types`, `email_validation`, `latex_repair`, `latex_rule_repair`, `workspace`, `book_pagination`, `archive_import`)
3. **`crates/pdf-studio-orient` (`wasm32` + `rlib`)** — 1/1 4-cardinal-angle orientation test passing
4. **`crates/pdf-studio-cv` (`wasm32` + `rlib`)** — 4/4 scanner filter, warp, stain eraser & edge detector tests passing
5. **`crates/pdf-studio-export` (`wasm32` + `rlib`)** — 3/3 PDF-1.4, PKZIP & ECMA-376 DOCX tests passing
6. **`crates/pdf-studio-api` (Axum Router `rlib`)** — 2/2 integration & SSE multi-provider failover tests passing
7. **`crates/pdf-studio-server` (Standalone Axum Binary)** — serves API + static SPA
8. **`crates/pdf-studio-vercel` (Vercel Rust Serverless Function)** — `api/rs_router.rs` via `vercel_runtime`
9. **`crates/pdf-studio-web` (Leptos 0.7 CSR WASM Frontend)** — compiles cleanly to `wasm32-unknown-unknown` with 0 warnings (`App`, `Header`, `Dashboard`, `AuthModal`, `UserProfile`, `SettingsModal`, `ImportWorkspaceModal`, `OfflineBanner`, `ToastRegion`, `Modal`, `ConfirmDialog`, `supabase`, `theme`, `storage`, `icons`)

> **Note on Live Preview Safety:** The existing Vite/React app in `src/` remains intact until Milestone 6 cutover so deployments stay 100% live and usable at every intermediate checkpoint.

---

## Copy-Paste Continuation Prompt (For Resuming In Another Account / New Chat)

```text
Continue rebuilding this entire web application in 100% pure Rust on branch `v0/rust-rebuild` (base branch `rust-branch` of `sieixjd8291/pdf-question-extractor-ai`). Read `RUST_MIGRATION_CONTINUATION.md` and `Cargo.toml` first!

Strict non-negotiable rules:
1. Zero malware, trojans, backdoors, telemetry, or unsafe shell execution.
2. 100% Vercel WebApp architecture (Vercel Rust Serverless Functions in `crates/pdf-studio-vercel` + Browser WASM in `crates/pdf-studio-web`), NOT a native desktop app.
3. 100% pure, idiomatic, optimized Rust (`opt-level = 3`, fat LTO) verified with `export PATH="$HOME/.cargo/bin:$PATH" && cargo test --workspace --exclude pdf-studio-web && cargo check --target wasm32-unknown-unknown -p pdf-studio-web` (0 errors, 0 warnings).
4. DO NOT CHANGE THE UI OR MAIN FUNCTIONALITY AT ALL — preserve every CSS class in `src/index.css`, `src/ui.css`, `src/components/LaTeXRepairAssistant.css`, and `src/components/assignment/assignment.css`, theme behavior, keyboard shortcuts, Supabase auth/cloud-sync, and all 5 tools.

Milestones 1, 2, 3, and 4 (all 9 crates including `crates/pdf-studio-web` Leptos 0.7 CSR WASM App Shell, Theme, Supabase Auth/Cloud Sync, Pure-Rust ZIP/TAR Importer, Settings, and Dashboard) are complete and passing 25/25 tests with 0 warnings.

Pick up immediately at **Milestone 5**: port the Question Extractor, Book Chapter Mapper, and LaTeX Studio tool screens into `crates/pdf-studio-web/src/tools/` and wire them into `crates/pdf-studio-web/src/app.rs` (replacing the Milestone 5 placeholders), then proceed to **Milestone 6** (Cam Scanner + Assignment Maker WASM UI + final `vercel.json` cutover). Constantly keep `RUST_MIGRATION_CONTINUATION.md` updated, commit & push to `v0/rust-rebuild` (and call `SyncGit`), and stop cleanly before hitting any credit budget limit you are given.
```
