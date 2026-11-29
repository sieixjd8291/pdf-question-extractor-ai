# PDF Studio

PDF Studio uses a Leptos WebAssembly frontend, a Cloudflare Worker for the hosted document AI endpoints, and a standalone Axum server for local development and native LaTeX.

Six integrated browser workflows are included:
1. **Dashboard & Cloud Workspace** — Overleaf/Prism-style folders & projects browser with Supabase GoTrue Auth, PostgREST manifests, gzipped object storage sync, and offline local persistence.
2. **Book Chapter Mapper** — TOC, PDF bookmark, and AI-assisted chapter range discovery with PDF-1.4 chapter splitting and batch PKZIP export (`pdf-studio-core::book_pagination` + `pdf-studio-export`).
3. **Question Extractor** — Hybrid AI + deterministic layout question boundary detection, 4-angle orientation auto-correction (`pdf-studio-orient`), interactive crop & magnifier editor, and PNG / JPG / PDF / PKZIP export.
4. **LaTeX Studio** — Split-pane `.tex` editor and offline rule-based quick fixes. PDF compilation and compile-verified AI repair require the standalone server until the Cloudflare equivalents are verified.
5. **Cam Scanner** — Live WebRTC camera capture + image/PDF import, automatic document quad detection, perspective & curved-book-spread warp, flat-field scan filters, chamfer paper-stain eraser (`pdf-studio-cv`), binary-search size compressor, and PDF / JPG / PNG / PKZIP export.
6. **Assignment Maker** — Realistic multi-page handwriting engine (`rust/handwriting-engine`) with 68+ handwriting fonts, custom `.ttf`/`.otf` font upload, 4 pen physics profiles, procedural & photo paper templates, auto-mistakes, freeform block arrange mode, and PDF / DOCX / JPG / PNG / PKZIP export.

---

## Pure-Rust Workspace Structure

```text
Cargo.toml                       # Rust workspace manifest
.cargo/config.toml               # Cargo aliases (`cargo dev`, `cargo build-web`, `cargo check-all`, `cargo xtask`)
workers/                         # Cloudflare API routes and static response headers
crates/
  pdf-studio-core/               # Shared types, workspace tree, archive importer (ZIP/TAR.GZ), pagination, LaTeX rules, question detector
  pdf-studio-orient/             # Pure-Rust 0°/90°/180°/270° EXIF + projection + Sobel orientation engine
  pdf-studio-cv/                 # Pure-Rust scanner filters, quad/curved warp, stain eraser, contour edge detector
  pdf-studio-export/             # Pure-Rust PDF-1.4, ECMA-376 DOCX, and PKZIP writers
  pdf-studio-api/                # Pure-Rust Axum router (`/api/health`, Gemini AI routes, LaTeX compile & SSE repair)
  pdf-studio-server/             # Standalone Axum server binary serving `/api/*` + SPA `dist/`
  pdf-studio-web/                # Leptos 0.7 CSR WASM frontend and Trunk config
  pdf-studio-xtask/              # Rust build, generated browser assets, and Supabase provisioning resources
rust/
  handwriting-engine/            # Pure-Rust procedural paper, glyph layout, RNG, ink texture & photo realism engine
public/                          # Static fonts (`/fonts/handwriting/*`), paper textures (`/papers/*`), and `/favicon.svg`
workers/_headers                 # Headers copied into the static build
wrangler.jsonc                   # Cloudflare Worker and static asset configuration
scripts/build-cloudflare.sh      # WASM build and Workers Free asset checks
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
- `cargo xtask build` produces the optimized fat-LTO WASM frontend in `dist/` and the native server binary at `target/release/pdf-studio-server`.

---

## Cloudflare Workers Free staging

1. Connect the migration branch to a separate Workers Free project named `pdf-studio-staging`. In Workers Builds, use `bash scripts/build-cloudflare.sh` as the build command and `npx --yes wrangler@4 deploy --name pdf-studio-staging` as the deploy command. `wrangler.jsonc` serves `dist/` and routes `/api/*` to the Worker.
2. Set `VITE_SUPABASE_URL` and `VITE_SUPABASE_ANON_KEY` as **build variables**, not Worker secrets. Use only the public anon key, never the service-role key. Add the exact staging callback URL to the existing Supabase redirect allowlist and preserve existing redirect URLs.
3. Set a personal Gemini key in **Settings → Gemini AI**. The Worker does not use a shared key or Vercel credentials. Confirm the project is on Gemini Free and check its quotas in Google AI Studio. Google may use Free-tier inputs to improve its products; use non-sensitive files for verification.
4. Before cutover, verify SPA deep links, Supabase login and file sync, the three Gemini endpoints, and Workers Free usage with representative files. `/api/health` confirms the Worker is running, not that every feature has migrated.

Cloudflare LaTeX compilation and AI repair still return HTTP 501. Keep this as a staging migration until a compatible private compiler is verified. The standalone Axum server can compile with installed TeX engines or a trusted `LATEX_COMPILER_URL`; public compiler fallbacks are disabled by default. Do not set `LATEX_ALLOW_PUBLIC_COMPILERS=1` on installations handling private documents.
