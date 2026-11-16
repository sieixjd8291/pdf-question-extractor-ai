# Pure-Rust WebApp Rebuild — Master Architecture, Todo Checklist & Continuation Handoff

> **Repository:** `sieixjd8291/pdf-question-extractor-ai`
> **Base Branch:** `rust-branch` | **Active Working Branch:** `v0/rust-rebuild`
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

---

## Continuation & Next-Session Handoff Guide (Copy-Paste into Any New v0 Account / Session)

### Current Status
- **100% of requested Pure-Rust rebuild + 100% of legacy TypeScript/React/Express/Vite/npm file purge are COMPLETE** on branch `v0/rust-rebuild` (base branch: `rust-branch`).
- **Remaining tasks from current scope:** None — ready to open/merge Pull Request from `v0/rust-rebuild` into `rust-branch` or add new features in pure Rust.

### Exact Continuation Prompt for a New Account / Chat
```text
Connect to repository `sieixjd8291/pdf-question-extractor-ai` (base branch `rust-branch`) and switch to working branch `v0/rust-rebuild` (`git fetch origin v0/rust-rebuild && git checkout v0/rust-rebuild`). Read `RUST_MIGRATION_CONTINUATION.md`, `Cargo.toml`, `.cargo/config.toml`, `vercel.json`, and `README.md`.

Current state on `v0/rust-rebuild`:
- Milestones 1 through 7 are 100% complete: the entire web application is pure Rust (zero TypeScript, JavaScript, React, Express, Vite, or npm files anywhere in the repo).
- Frontend: Leptos 0.7 CSR WASM (`crates/pdf-studio-web` + `crates/pdf-studio-web/styles/*.css`) built into `dist/` via `cargo build-web` (`crates/pdf-studio-xtask` + Trunk).
- Backend: Axum (`crates/pdf-studio-api`) served locally via `cargo dev` (`crates/pdf-studio-server` on port 3000) and on Vercel via `api/rs_router.rs` + `crates/pdf-studio-vercel`.
- Verify health anytime with:
  `export PATH="$HOME/.cargo/bin:$PATH" && cargo check-all`
- Start dev preview anytime with:
  `export PATH="$HOME/.cargo/bin:$PATH" && cargo dev`

From here, help me with the next feature/change or open/update the Pull Request from `v0/rust-rebuild` into `rust-branch` while preserving all 4 strict guardrails in `RUST_MIGRATION_CONTINUATION.md`.
```
