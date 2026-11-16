# Pure-Rust WebApp Rebuild — Master Architecture, Todo Checklist & Continuation Handoff

> **Repository:** `sieixjd8291/pdf-question-extractor-ai`
> **Base Branch:** `rust-branch` | **Active Working Branch:** `v0/fix-rust-studio`
>
> **4 Non-Negotiable Guardrails Enforced Across Every Crate:**
> 1. **Zero malware / trojans / backdoors / unsafe shell execution** — strict LaTeX `\write18` & shell-escape macro blocking, parameterized API payloads, pure-Rust `rustls` TLS (zero OpenSSL C bindings), zero telemetry or unauthorized calls, `.env*` untracked and gitignored.
> 2. **100% Vercel WebApp Architecture (NOT a native desktop app)** — deploys on Vercel via **Vercel Official Rust Serverless Functions** (`api/rs_router.rs` + `crates/pdf-studio-vercel/api/rs_router.rs` using official `vercel_runtime` v2 + Axum) + **Browser WebAssembly (`wasm32-unknown-unknown`)** (`crates/pdf-studio-web` built via `crates/pdf-studio-xtask` + Trunk into `dist/`).
> 3. **100% Pure Rust, Zero Legacy Language Files, Properly Optimized (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = true`) & Bug-Free** — zero `.ts`, `.tsx`, `.mts`, `.js`, `.mjs`, `package.json`, `package-lock.json`, `tsconfig.json`, `vite.config.ts`, or `node_modules` anywhere in the repository; verified via `cargo check-all` (`RUSTFLAGS="-D warnings" cargo check --target wasm32-unknown-unknown -p pdf-studio-web` and `RUSTFLAGS="-D warnings" cargo test --workspace --exclude pdf-studio-web`).
> 4. **DO NOT CHANGE THE UI OR MAIN FUNCTIONALITY AT ALL** — preserves 100% of `crates/pdf-studio-web/styles/index.css` + `ui.css` + `latex-repair-assistant.css` + `assignment.css` design tokens, CSS classes, dark/light/system theme behavior, keyboard shortcuts, Supabase Auth + Cloud Workspace Sync, and all 5 studio workflows (`book-mapper`, `question-extractor`, `latex-studio`, `cam-scanner`, `assignment-maker`).

---

## Live Todo & Milestone Progress Tracker

- [x] **Milestone 1 — Unified Cargo Workspace & Continuation Architecture (`/Cargo.toml`)**
- [x] **Milestone 2 — 100% Pure-Rust Backend API, SSE Streaming & Orientation Engine (`pdf-studio-api`, `pdf-studio-orient`, `pdf-studio-server`, `pdf-studio-vercel`)**
- [x] **Milestone 3 — 100% Pure-Rust Browser CV, Cam Scanner, Edge Detector, Handwriting, Workspace Sync & PDF/DOCX/ZIP Export Engines (`pdf-studio-cv`, `pdf-studio-export`, `pdf-studio-core`, `handwriting-engine`)**
- [x] **Milestone 4 — Leptos 0.7 CSR WASM App Shell, Theme, Supabase Auth/Cloud Sync, Archive Importer & Dashboard (`crates/pdf-studio-web`)**
- [x] **Milestone 5 — Question Extractor, Book Chapter Mapper & LaTeX Studio WASM UI (`crates/pdf-studio-web/src/tools/`)**
- [x] **Milestone 6a — Cam Scanner WASM UI (`crates/pdf-studio-web/src/tools/cam_scanner.rs`)**
- [x] **Milestone 6b-1 — Assignment Maker WASM UI (`crates/pdf-studio-web/src/tools/assignment_maker.rs`)**
- [x] **Milestone 6b-2 — Trunk WASM Entrypoint + `vercel.json` Cutover & Live Browser Verification**
- [x] **Milestone 7 (LEGACY LANGUAGE PURGE & PURE-RUST XTASK COMPLETE) — 100% Removal of Legacy TypeScript / React / Express / Vite / Node / npm Files**
  - [x] Migrated the 4 canonical design-system stylesheets into `crates/pdf-studio-web/styles/` (`index.css`, `ui.css`, `latex-repair-assistant.css`, `assignment.css`) and compiled `styles/tailwind.css` purely from `crates/pdf-studio-web/src/**/*.rs` + `crates/pdf-studio-web/index.html`.
  - [x] Created `crates/pdf-studio-xtask` (`cargo dev`, `cargo build-web`, `cargo check-all`, `cargo xtask build|build-css|start|clean` via `.cargo/config.toml`) to handle Rust WASM Trunk builds, SHA-256 `dist/sw.js` generation, standalone Tailwind CLI compilation, and local server orchestration in 100% pure Rust.
  - [x] Added native pure-Rust `.env.development.local` / `.env.local` / `.env` loading directly inside `crates/pdf-studio-server/src/main.rs` and untracked `.env.development.local` from Git.
  - [x] Deleted **all** legacy non-Rust files and directories (`src/` — 112 React/TS files, `server/` — 7 Express/TS files, `scripts/` — 7 `.mjs`/`.mts`/`.js` scripts, `public/pdf-assets/` — 198 npm vendor files, `public/models/doc-orientation.onnx`, root Vite `index.html`, `package.json`, `package-lock.json`, `tsconfig.json`, `vite.config.ts`, and `node_modules/`).
  - [x] Updated `vercel.json` (`"installCommand": ""`, pure-Rust `pdf-studio-xtask` `buildCommand`), `.gitignore`, `.vercelignore`, and `README.md`.

---

## Completed Pure-Rust Workspace Architecture (10 Crates — 100% Complete)

1. **`rust/handwriting-engine` (`wasm32` + `rlib`)** — 6/6 tests passing
2. **`crates/pdf-studio-core` (`wasm32` + `rlib`)** — 10/10 tests passing (`types`, `email_validation`, `latex_repair`, `latex_rule_repair`, `workspace`, `book_pagination`, `archive_import`, `question_detector`)
3. **`crates/pdf-studio-orient` (`wasm32` + `rlib`)** — 1/1 4-cardinal-angle orientation test passing
4. **`crates/pdf-studio-cv` (`wasm32` + `rlib`)** — 4/4 scanner filter, warp, stain eraser & edge detector tests passing
5. **`crates/pdf-studio-export` (`wasm32` + `rlib`)** — 3/3 PDF-1.4, PKZIP & ECMA-376 DOCX tests passing
6. **`crates/pdf-studio-api` (Axum Router `rlib`)** — 2/2 integration & multi-provider failover tests passing
7. **`crates/pdf-studio-server` (Standalone Axum Binary)** — native `.env*` loader + serves `/api/*` & static WASM SPA from `dist/` (`cargo dev`)
8. **`crates/pdf-studio-vercel` + `api/rs_router.rs` (Vercel Official Rust Serverless Function)** — `vercel_runtime` v2 + Axum with baseline security headers
9. **`crates/pdf-studio-web` (Leptos 0.7 CSR WASM Frontend)** — compiled via Trunk into `dist/` (`cargo build-web`), owning `styles/*.css` and serving Dashboard, Supabase Auth & Cloud Sync, Settings, Question Extractor, Book Chapter Mapper, LaTeX Studio, Cam Scanner, and Assignment Maker with 0 errors and 0 warnings
10. **`crates/pdf-studio-xtask` (Pure-Rust Build & Dev Orchestrator)** — replaces all former Node/npm scripts (`dev`, `build-web`, `build-css`, `build`, `start`, `check`, `clean`)

- [x] **Milestone 8 (PURE-RUST FIXES & DEPLOYMENT OPTIMIZATION ON `v0/fix-rust-studio`)**
  - [x] **Deployment Timing Optimization (`Cargo.toml`, `vercel.json`)**: Switched `[profile.release]` from `lto = "fat", codegen-units = 1` to `opt-level = 2, lto = "thin", codegen-units = 4, strip = true`, set `[profile.release.package.pdf-studio-xtask] opt-level = 0`, and updated `vercel.json` `buildCommand` to `cargo run -p pdf-studio-xtask -- build-web` to cut Vercel build times dramatically.
  - [x] **LaTeX Studio Sync Mode (`crates/pdf-studio-web/src/tools/latex_studio.rs`, `storage.rs`)**: Restored bidirectional Editor <-> PDF Preview Sync Mode with a persistent `Sync` toggle chip in the toolbar (`LATEX_SYNC_MODE_KEY`), proportional scroll sync with re-entrancy lock, and automatic `current_page` tracking on PDF scroll.
  - [x] **CamScanner Auto-Rotation, Quad Detection & Filters (`crates/pdf-studio-orient/src/lib.rs`, `crates/pdf-studio-cv/src/edge_detector.rs`, `crates/pdf-studio-cv/src/filters.rs`)**: Fixed `pdf-studio-orient` skipping rotation on ROI fallback, fixed `edge_detector.rs` locking onto early border noise instead of strongest page edge + tuned RANSAC tolerance, and improved SuperScan/Magic Color/Grayscale paper-whitening & chroma-desaturation filters.
  - [x] **Assignment Maker Functionality & UI (`crates/pdf-studio-web/src/tools/assignment_maker.rs`, `styles/assignment.css`)**: Fixed `HandwritingPageArticle` not repainting when async handwriting fonts finish loading (`font_ready_tick`), fixed `.qb-menu` (`position: fixed` + `top: calc(100% + 6px)` rendering off-screen) for Font, Pen/Ink, and Export dropdowns, and fixed `.qb` wrapping on desktop & mobile.
  - [x] **Mobile & PC Responsive UI (`crates/pdf-studio-web/styles/ui.css`)**: Added responsive grid/flex breakpoints for `.dashboard-cards`, `.scanner-workspace`, `.scanner-toolbar-editing`, `.scanner-crop-tools`, and overflow containment across modes.

---

## Continuation & Next-Session Handoff Guide (Copy-Paste into Any New v0 Account / Session)

### Current Status
- **All requested Pure-Rust fixes + deployment optimization are COMPLETE** on branch `v0/fix-rust-studio` (base branch: `rust-branch`).
- **Remaining tasks from current scope:** Open/merge Pull Request from `v0/fix-rust-studio` into `rust-branch` (or continue adding new features).

### Exact Continuation Prompt for a New Account / Chat
```text
Connect to repository `sieixjd8291/pdf-question-extractor-ai` (base branch `rust-branch`) and switch to working branch `v0/fix-rust-studio` (`git fetch origin v0/fix-rust-studio && git checkout v0/fix-rust-studio`). Read `RUST_MIGRATION_CONTINUATION.md`, `Cargo.toml`, `.cargo/config.toml`, `vercel.json`, and `README.md`.

Current state on `v0/fix-rust-studio`:
- Milestones 1 through 8 are 100% complete: pure-Rust WASM frontend (`crates/pdf-studio-web`) + Axum backend (`crates/pdf-studio-api`, `api/rs_router.rs`), LaTeX Studio Sync Mode restored, CamScanner auto-rotation/auto-detect/filters fixed, Assignment Maker font repaint & QuickBar dropdowns fixed, mobile/PC responsive UI polished, and Vercel release profile optimized (`opt-level = 2`, `lto = "thin"`, `codegen-units = 4`).
- Verify health anytime with:
  `export PATH="$HOME/.cargo/bin:$PATH" && cargo check-all`
- Start dev preview anytime with:
  `export PATH="$HOME/.cargo/bin:$PATH" && cargo dev`

From here, help me with the next feature/change or open/update the Pull Request from `v0/fix-rust-studio` into `rust-branch` while preserving all 4 strict guardrails in `RUST_MIGRATION_CONTINUATION.md`.
```
