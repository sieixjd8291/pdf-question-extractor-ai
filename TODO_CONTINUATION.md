## Goal & Exact Issue
Remove completely unused files and dead/obsolete code from the pure-Rust PDF Studio webapp to reduce bloat and storage without breaking any active features or Vercel deployment. Keep `/api/analyze-page` (intended for scanned PDF fallback) and keep `package.json` as a minimal stub.

## Task Checklist
- [x] Task 1: Remove duplicate Vercel binary, unused `engines` re-export, and duplicate `.gitignore` entries
  - [x] Delete `crates/pdf-studio-vercel/api/rs_router.rs` and remove `[[bin]] name = "pdf-studio-vercel-fn"` from `crates/pdf-studio-vercel/Cargo.toml`
  - [x] Remove unused `pub mod engines` block from `crates/pdf-studio-web/src/lib.rs`
  - [x] Deduplicate repeated ignore entries in `.gitignore`
- [x] Task 2: Remove dead C-ABI WASM exports and unused `cdylib` crate types
  - [x] Remove `layout_for`, `cv_alloc`, `cv_free`, `cv_detect_document_quad`, `cv_enhance_rgba` from `crates/pdf-studio-cv/src/lib.rs` and change `crate-type` to `["rlib"]` in `crates/pdf-studio-cv/Cargo.toml`
  - [x] Remove `OUT_F32`, `OUT_U8`, `layout_for`, and all `hw_*` C-ABI functions from `rust/handwriting-engine/src/lib.rs` and change `crate-type` to `["rlib"]` in `rust/handwriting-engine/Cargo.toml`
- [x] Task 3: Remove uncalled backend API routes & handlers (`crates/pdf-studio-api`)
  - [x] Remove `/api/validate-crop`, `/api/map-book-chapters`, `/api/detect-orientation`, `/api/local-orient`, `/api/validate-gemini-key` routes/tests from `crates/pdf-studio-api/src/lib.rs`
  - [x] Remove corresponding handler functions from `crates/pdf-studio-api/src/ai_handlers.rs`
  - [x] Remove unused `pdf-studio-orient` (and any other now-unused deps like `base64`/`Multipart`) from `crates/pdf-studio-api/Cargo.toml` if unused
- [ ] Task 4: Prune unused CV helpers and unused `IconKind` variants
  - [ ] Remove test-only `prepare_local_edges` / `detect_document_quad_rgba` (and their dead helpers/tests) in `crates/pdf-studio-cv/src/edge_detector.rs` and `crates/pdf-studio-cv/src/lib.rs`
  - [ ] Remove `#[allow(dead_code)]` and unused `IconKind` variants from `crates/pdf-studio-web/src/icons.rs`

## Changes & Verification
- Deleted `crates/pdf-studio-vercel/api/rs_router.rs`
- Edited `crates/pdf-studio-vercel/Cargo.toml`, `crates/pdf-studio-web/src/lib.rs`, `.gitignore`
- Edited `crates/pdf-studio-cv/src/lib.rs`, `crates/pdf-studio-cv/Cargo.toml`
- Edited `rust/handwriting-engine/src/lib.rs`, `rust/handwriting-engine/Cargo.toml`
- Edited `crates/pdf-studio-api/Cargo.toml`, `crates/pdf-studio-api/src/lib.rs`, `crates/pdf-studio-api/src/ai_handlers.rs`
- Verification: `cargo` unavailable in sandbox; `git diff --check` pending for Task 3. Local/CI `cargo check` & `cargo test` still required.
