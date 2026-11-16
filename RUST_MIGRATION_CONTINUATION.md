# Pure-Rust WebApp Rebuild — Master Architecture, Todo Checklist & Continuation Handoff

> **Repository:** `sieixjd8291/pdf-question-extractor-ai`
> **Base Branch:** `rust-branch` | **Active Working Branch:** `v0/fix-vercel-rust-build`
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
- [x] **Milestone 8 (VERCEL CLOUD BUILD FIXES COMPLETE) — `@vercel/rust` `.cargo/config.toml` Fix, `vercel.json` Schema Fix & `wasm-bindgen` `target_features` Fix**
  - [x] **Fixed `Error: [BUILD_FAILED] Cannot read properties of undefined (reading 'target')`:** `@vercel/rust` (`packages/rust/src/index.ts`) parses `.cargo/config.toml` and evaluates `cargoBuildConfiguration?.build.target ?? ''` without optional chaining on `.build`. Added an explicit `[build]` table to `.cargo/config.toml` so `cargoBuildConfiguration.build` is `{}` instead of `undefined` when building `api/rs_router.rs`.
  - [x] **Fixed `vercel.json` 256-character `buildCommand` schema limit:** Shortened `buildCommand` from 279 characters to 148 characters (`export PATH="$HOME/.cargo/bin:$PATH"; command -v cargo >/dev/null || curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal; cargo build-web`) so Vercel schema validation succeeds across all projects without dashboard overrides.
  - [x] **Fixed `wasm-bindgen` `target_features` warning:** Scoped `CARGO_PROFILE_RELEASE_STRIP=none` inside `pdf-studio-xtask` `build_web()` when invoking `trunk build --release` so `wasm-bindgen` reads the `.wasm` `target_features` custom section cleanly while keeping `strip = true` in `Cargo.toml` `[profile.release]` for native binaries (`rs_router` and `pdf-studio-server`).
  - [x] **Untracked `.env.development.local` from Git index** (`git rm --cached .env.development.local`) and tightened `.vercelignore` (`target/`, `dist/`).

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

### Current Status & Remaining Deployment Checklist
- **Completed in branch `v0/fix-vercel-rust-build` (branched from `rust-branch`):**
  - `[x]` Milestones 1–7: 100% Pure-Rust WebApp (Leptos 0.7 CSR WASM + Axum / `vercel_runtime` v2 + `pdf-studio-xtask`).
  - `[x]` Milestone 8: Fixed Vercel build crash (`Cannot read properties of undefined (reading 'target')` in `@vercel/rust` via `[build]` in `.cargo/config.toml`), shortened `vercel.json` `buildCommand` to 148 chars (< 256-char schema max), fixed `wasm-bindgen` `target_features` strip warning in `pdf-studio-xtask`, and removed tracked `.env.development.local` from Git.
- **Next Steps to Ship / Continue in Any Account:**
  1. `[ ]` Merge PR from `v0/fix-vercel-rust-build` -> `rust-branch` on GitHub (or merge `rust-branch` -> `main` via PR #69 when ready for production).
  2. `[ ]` In Vercel Project Settings -> **Build and Deployment**, verify **Build Command** and **Install Command** UI toggles are **NOT overriding** `vercel.json` with legacy `npm run vercel-build` / `npm install` (turn off Project Settings Override toggles so `vercel.json` controls the build).
  3. `[ ]` Trigger a Vercel deployment on `rust-branch` (or `main` after merging) and verify both static WASM routes (`/`) and Rust serverless API routes (`/api/health` or AI/LaTeX endpoints).
  4. `[ ]` Continue adding any new PDF Studio features in pure Rust under `crates/`.

### Exact Continuation Prompt for a New Account / Chat
```text
Connect to repository `sieixjd8291/pdf-question-extractor-ai` and check out branch `v0/fix-vercel-rust-build` (or `rust-branch` if the PR from `v0/fix-vercel-rust-build` has already been merged):
`git fetch origin rust-branch v0/fix-vercel-rust-build && git checkout v0/fix-vercel-rust-build`

Read `RUST_MIGRATION_CONTINUATION.md`, `Cargo.toml`, `.cargo/config.toml`, `vercel.json`, and `README.md` first.

Context of completed work:
- Milestones 1–7: 100% pure-Rust PDF Studio WebApp (zero TypeScript/JS/React/Express/Vite/npm files). Frontend is Leptos 0.7 CSR WASM (`crates/pdf-studio-web`) built into `dist/` via `cargo build-web` (`crates/pdf-studio-xtask` + Trunk). Backend is Axum (`crates/pdf-studio-api`), served locally by `crates/pdf-studio-server` (`cargo dev` on port 3000) and on Vercel by `api/rs_router.rs` + `crates/pdf-studio-vercel` (`vercel_runtime` v2).
- Milestone 8 (Vercel Build Fix on `v0/fix-vercel-rust-build`):
  1. Added `[build]` table to `.cargo/config.toml` so `@vercel/rust` (`cargoBuildConfiguration?.build.target ?? ''`) never throws `Cannot read properties of undefined (reading 'target')`.
  2. Shortened `vercel.json` `buildCommand` to 148 chars (< 256-char Vercel schema limit).
  3. Set `CARGO_PROFILE_RELEASE_STRIP=none` for the `trunk build --release` step in `crates/pdf-studio-xtask/src/main.rs` so `wasm-bindgen` preserves `target_features`, while keeping `strip = true` in `Cargo.toml` for native release binaries.
  4. Untracked `.env.development.local` from Git (`git rm --cached`) and cleaned `.vercelignore`.

Quick verification commands:
- Strict check & unit tests: `export PATH="$HOME/.cargo/bin:$PATH" && cargo check-all`
- Check Vercel Rust binary: `export PATH="$HOME/.cargo/bin:$PATH" && RUSTFLAGS="-D warnings" cargo check --bin rs_router`
- Start dev server preview: `export PATH="$HOME/.cargo/bin:$PATH" && cargo dev`

Continue from the "Next Steps to Ship / Continue" checklist in `RUST_MIGRATION_CONTINUATION.md` while strictly maintaining all 4 guardrails.
```
