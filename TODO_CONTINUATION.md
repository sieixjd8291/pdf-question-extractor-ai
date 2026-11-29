# TODO Continuation — Cloudflare Migration Full Parity Fix

## Goal & Requirements
- Make the Cloudflare Workers deployment (`v0/cloudflare-free`) work identically to the original Vercel `rust-branch` across **Supabase Auth / PostgREST / Storage**, **LaTeX compile & AI repair**, **Gemini AI APIs**, and **static asset headers**.
- Fix why Supabase stopped working on Cloudflare: Cloudflare Worker runtime environment variables (`VITE_SUPABASE_URL` / `NEXT_PUBLIC_SUPABASE_URL` / `SUPABASE_URL`, `VITE_SUPABASE_ANON_KEY` / `NEXT_PUBLIC_SUPABASE_ANON_KEY` / `SUPABASE_ANON_KEY`) were never delivered to the WASM frontend (`window.__PDF_STUDIO_ENV__`).
- Fix regressions introduced during the Cloudflare migration compared to `rust-branch` (public LaTeX compilers blocked by default, wrong `X-LaTeX-Compiler-Via` header name, 2 MiB Gemini body limit, missing `/api/health` fields, missing static cache headers).
- Keep the app compiling and working cleanly at every pause point.

## Task Checklist
- [x] Task 1: Deliver runtime Supabase config to the WASM app via `/api/env.js`
  - [x] Add `GET`/`HEAD` `/api/env.js` in `workers/index.mjs` serving `window.__PDF_STUDIO_ENV__` from Worker runtime `env` (`VITE_SUPABASE_*`, `NEXT_PUBLIC_SUPABASE_*`, `SUPABASE_*`)
  - [x] Add matching `GET` `/api/env.js` in `crates/pdf-studio-api/src/lib.rs` for local Rust server parity
  - [x] Load `<script src="/api/env.js"></script>` before WASM boot in `crates/pdf-studio-xtask/src/web_shell.rs`
  - [x] Accept `VITE_*`, `NEXT_PUBLIC_*`, and `SUPABASE_*` keys in `resolve_supabase_config()` in `crates/pdf-studio-web/src/supabase.rs`
- [ ] Task 2: Restore `rust-branch` LaTeX compilation & header parity
  - [ ] Enable public remote LaTeX compilers by default unless explicitly disabled (`LATEX_ALLOW_PUBLIC_COMPILERS=0`/`false`) in `workers/latex.mjs` and `crates/pdf-studio-api/src/latex_handler.rs`
  - [ ] Fix `/api/latex-compile` header name in `workers/index.mjs` (`X-LaTeX-Via` instead of `X-LaTeX-Compiler-Via`, matching `latex_studio.rs` and `pdf-studio-api`)
  - [ ] Verify `/api/latex-repair` payload/response fields match `crates/pdf-studio-web/src/tools/latex_studio.rs`
- [ ] Task 3: Restore Gemini AI, `/api/health`, static cache headers, and Cloudflare docs parity
  - [ ] Align `/api/health` response shape (`hasApiKey`, `models`, `timestamp`, `supabaseConfigured`, etc.) in `workers/index.mjs`
  - [ ] Raise `maxBodyBytes` (2 MiB -> 16 MiB), match `thinkingConfig` (`gemini-2.5` `thinkingBudget: 0`), flexible image MIME parsing, and timeouts in `workers/gemini.mjs` to match `crates/pdf-studio-api/src/ai_handlers.rs`
  - [ ] Restore `/fonts/*`, `/papers/*`, `/models/*` cache headers in `workers/_headers` from `rust-branch`'s `vercel.json`
  - [ ] Update `README.md` Cloudflare deployment & Supabase Redirect URL instructions

## Changes & Verification
- Modified:
  - `workers/index.mjs`: added `resolvePublicSupabaseEnv`, `handleEnvScript` for `GET`/`HEAD /api/env.js`.
  - `crates/pdf-studio-api/src/lib.rs`: added `first_non_empty_env`, `env_js_route` on `GET /api/env.js`.
  - `crates/pdf-studio-xtask/src/web_shell.rs`: added `<script src="/api/env.js"></script>` before WASM `<link data-trunk rel="rust">`.
  - `crates/pdf-studio-web/src/supabase.rs`: added `read_env_obj_key` and updated `resolve_supabase_config()` to accept `VITE_*`, `NEXT_PUBLIC_*`, and `SUPABASE_*` at both compile time and runtime.
- Check: Pending fast syntax check for Task 1.
- Next step: Task 2 — restore default-enabled public LaTeX compilation in `workers/latex.mjs` and `crates/pdf-studio-api/src/latex_handler.rs`, and fix `X-LaTeX-Via` in `workers/index.mjs`.
