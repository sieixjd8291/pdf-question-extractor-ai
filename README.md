# PDF Studio (100% Pure Rust Web Application)

PDF Studio is a 100% pure-Rust web application combining a **Leptos 0.7 Client-Side Rendered WebAssembly (`wasm32-unknown-unknown`) frontend** (`crates/pdf-studio-web`) with an **Axum backend** (`crates/pdf-studio-api`, `crates/pdf-studio-server`, and Vercel's Official Rust Runtime `api/rs_router.rs` + `crates/pdf-studio-vercel`).

Five integrated browser workflows are included:
1. **Dashboard & Cloud Workspace** — Overleaf/Prism-style folders & projects browser with Supabase GoTrue Auth, PostgREST manifests, gzipped object storage sync, and offline local persistence.
2. **Book Chapter Mapper** — TOC, PDF bookmark, and AI-assisted chapter range discovery with PDF-1.4 chapter splitting and batch PKZIP export (`pdf-studio-core::book_pagination` + `pdf-studio-export`).
3. **Question Extractor** — Hybrid AI + deterministic layout question boundary detection, 4-angle orientation auto-correction (`pdf-studio-orient`), interactive crop & magnifier editor, and PNG / JPG / PDF / PKZIP export.
4. **LaTeX Studio** — Split-pane `.tex` editor, server/fallback PDF compilation (`/api/latex-compile`), offline rule-based quick-fix (`pdf-studio-core::latex_rule_repair`), and SSE multi-provider AI repair assistant (`/api/latex-repair`).
5. **Cam Scanner** — Live WebRTC camera capture + image/PDF import, automatic document quad detection, perspective & curved-book-spread warp, flat-field scan filters, chamfer paper-stain eraser (`pdf-studio-cv`), binary-search size compressor, and PDF / JPG / PNG / PKZIP export.
6. **Assignment Maker** — Realistic multi-page handwriting engine (`rust/handwriting-engine`) with 68+ handwriting fonts, custom `.ttf`/`.otf` font upload, 4 pen physics profiles, procedural & photo paper templates, auto-mistakes, freeform block arrange mode, and PDF / DOCX / JPG / PNG / PKZIP export.

---

## Pure-Rust Workspace Structure

```text
Cargo.toml                       # Root workspace + Vercel Rust Serverless bin (`rs_router`)
.cargo/config.toml               # Cargo aliases (`cargo dev`, `cargo build-web`, `cargo check-all`, `cargo xtask`)
api/rs_router.rs                 # Vercel Official Rust Serverless Function (`vercel_runtime` v2 + Axum)
crates/
  pdf-studio-core/               # Shared types, workspace tree, archive importer (ZIP/TAR.GZ), pagination, LaTeX rules, question detector
  pdf-studio-orient/             # Pure-Rust 0°/90°/180°/270° EXIF + projection + Sobel orientation engine
  pdf-studio-cv/                 # Pure-Rust scanner filters, quad/curved warp, stain eraser, contour edge detector
  pdf-studio-export/             # Pure-Rust PDF-1.4, ECMA-376 DOCX, and PKZIP writers
  pdf-studio-api/                # Pure-Rust Axum router (`/api/health`, Gemini AI routes, LaTeX compile & SSE repair)
  pdf-studio-server/             # Standalone Axum server binary serving `/api/*` + SPA `dist/`
  pdf-studio-vercel/             # Vercel Serverless adapter crate with baseline security headers
  pdf-studio-web/                # Leptos 0.7 CSR WASM frontend and Trunk config
  pdf-studio-xtask/              # Rust build, generated browser assets, and Supabase provisioning resources
rust/
  handwriting-engine/            # Pure-Rust procedural paper, glyph layout, RNG, ink texture & photo realism engine
public/                          # Static fonts (`/fonts/handwriting/*`), paper textures (`/papers/*`), and `/favicon.svg`
vercel.json                      # Zero-npm Vercel deployment configuration
```

---

## Requirements

- **Rust stable toolchain** (`rustup`, `cargo`, `rustc`) with target `wasm32-unknown-unknown`
- **Trunk** (`0.21.14+`) and **`wasm-bindgen-cli`** (`0.2.130`) — automatically installed into `~/.cargo/bin` by `cargo xtask` if missing
- A modern browser with WebAssembly and Canvas support

---

## Run Locally

```bash
cargo dev
```

`cargo dev` (alias for `cargo run --release -p pdf-studio-xtask -- dev`) builds the release WASM bundle into `dist/` via Trunk if needed, generates `dist/sw.js`, loads `.env.development.local` / `.env.local` / `.env`, and starts the pure-Rust Axum server on `http://0.0.0.0:3000` (or `PORT`).

To force a fresh WASM rebuild before starting the server:

```bash
cargo xtask dev --rebuild
```

The web build generates its Trunk HTML entry point and styles from Rust resource modules. PDF rendering and neural orientation still use PDF.js and ONNX Runtime Web, respectively, through Rust WASM bindings. If you change Tailwind inputs or utilities, refresh the tracked Rust stylesheet snapshot:

```bash
cargo xtask build-css
```

To provision a new Supabase project, generate the unchanged SQL files with `cargo xtask export-sql`. In the Supabase SQL Editor, apply the files in `target/supabase-sql/` in order: `supabase-schema.sql`, `supabase-storage-schema.sql`, then `activity-events-schema.sql`. Existing databases do not need to reapply them.

---

## Strict Verification & Production Build

```bash
cargo check-all
cargo xtask build
```

- `cargo check-all` runs `RUSTFLAGS="-D warnings" cargo check --target wasm32-unknown-unknown -p pdf-studio-web` and `RUSTFLAGS="-D warnings" cargo test --workspace --exclude pdf-studio-web` (zero warnings, all unit & integration tests passing).
- `cargo xtask build` produces the optimized WASM frontend in `dist/` and the native server binary at `target/release/pdf-studio-server`. Link-time optimization is disabled for WASM only to avoid a linker error.

---

## Deploy to Vercel

`vercel.json` deploys the repository directly with zero Node/npm dependencies:
1. **Static WASM Frontend (`dist/`)**: Built via `cargo run --locked -p pdf-studio-xtask -- build-web`. The build uses the committed `Cargo.lock` and generates release WASM without compiling the build helper in release mode.
2. **Serverless Rust API (`/api/*`)**: Routed to `api/rs_router.rs` compiled by Vercel's Official Rust Runtime (`vercel_runtime` v2 + Axum).
3. **Optional Environment Variables**:
   - `GEMINI_API_KEY`, `GEMINI_PRIMARY_MODEL`, `GEMINI_FALLBACK_MODEL` (optional server-side fallback; users can also configure their personal key in **Settings → Gemini AI**, sent per-request via `X-Gemini-API-Key`).
   - `SUPABASE_URL` / `VITE_SUPABASE_URL` and `SUPABASE_ANON_KEY` / `VITE_SUPABASE_ANON_KEY` for cloud workspace sync.
