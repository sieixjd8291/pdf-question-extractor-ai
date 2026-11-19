## Goal & Exact Issue
Fix LaTeX Studio compilation, AI repair, external CORS fallback, and error UI states on `rust-branch`:
- `/api/latex-compile` returned 502/503 when upstream `latex.ytotech.com` / `texlive.net` was unstable or slow; `/api/latex-repair` returned 502.
- Browser client in `crates/pdf-studio-web/src/tools/latex_studio.rs` fell back to direct browser `fetch` to `https://latex.ytotech.com/builds/sync` on 500/502/503/504, triggering CORS preflight errors and `net::ERR_FAILED`.
- Preview pane dumped raw JSON error body (`{"error":"..."}`) and duplicated error text; LaTeX Assistant error state needs clean separation between repairable compiler log errors vs. transient gateway/network failures, preserving last compiled PDF when appropriate.

## Task Checklist
- [x] Task 1: Fix Backend LaTeX Compilation & Repair Endpoints (`/api/latex-compile`, `/api/latex-repair`)
  - [x] Hardened `crates/pdf-studio-api/src/latex_handler.rs` (added 60s `ytotech` upstream cooldown, explicit `User-Agent`/`Accept` headers, tighter per-attempt timeouts 20s/24s, immediate backup fallback to `texlive.net` with 1 transient retry, structured `code`/`retryable` JSON error fields)
  - [x] Hardened `crates/pdf-studio-api/src/latex_repair_handler.rs` (added `connect_timeout` & `User-Agent` to `gateway_client`, fast-skip unconfigured AI Gateway models without burning retries, accurate HTTP status codes 401/429/503/504/502 with structured `code`/`retryable`, surfaced actual compiler error message in `automatically_repair_latex`)
- [x] Task 2: Resolve CORS & Network Failures on External Sync (`latex.ytotech.com/builds/sync`)
  - [x] Removed `FALLBACK_TEX_URL` and all direct browser-origin `fetch` calls to `https://latex.ytotech.com/builds/sync` in `crates/pdf-studio-web/src/tools/latex_studio.rs`
  - [x] Routed all compilation strictly through same-origin `/api/latex-compile` with 1 transient retry on 502/503/network error, raised `CLIENT_COMPILE_TIMEOUT_MS` to 48s, prevented raw JSON fallback into `CompileDiagnostic.log`, and preserved local editor source on failures
- [ ] Task 3: Align Preview Pane & LaTeX Assistant Error States
  - [ ] Inspect Preview error rendering and `LaTeXRepairAssistant` in `crates/pdf-studio-web/src/tools/latex_studio.rs`
  - [ ] Cleanly distinguish LaTeX syntax/compiler log errors vs. network/gateway/timeout errors (avoid duplicate message text or raw JSON display; preserve previously compiled PDF with a clear status/error banner when a subsequent compile hits a transient network/gateway error)
  - [ ] Ensure **Compile** loading/retry states and **LaTeX assistant** button behavior only enable/trigger repair when a repairable compiler log exists

## Changes & Verification
- Modified `crates/pdf-studio-api/src/latex_handler.rs`: `ytotech_cooldown`, `remote_client`, `compile_remote_texlive`, `compile_remote`.
- Modified `crates/pdf-studio-api/src/latex_repair_handler.rs`: `is_timeout_error`, `is_transient_provider_error`, `gateway_client`, `repair_latex`, `automatically_repair_latex`.
- Modified `crates/pdf-studio-web/src/tools/latex_studio.rs`: `CLIENT_COMPILE_TIMEOUT_MS`, `compile_latex_source` (removed `FALLBACK_TEX_URL` and unused `has_fatal_tex_error` import).
- Verification: `cargo` unavailable in sandbox (`CARGO_MISSING`); `git diff --check` passed (exit 0). Local/CI `cargo check` / `cargo test` still required.
