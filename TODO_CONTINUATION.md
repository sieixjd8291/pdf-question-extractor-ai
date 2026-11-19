# TODO Continuation

## Goal & Exact Issue
Fix 7 user-reported issues across LaTeX Studio and the web app:
1. LaTeX Studio compilation is extremely slow.
2. LaTeX Studio `Sync` button should live ONLY inside the account menu (default ON).
3. LaTeX Studio `Auto` compile toggle should live ONLY inside webapp Settings (not on toolbar).
4. LaTeX Assistant fails to work properly when a compilation error persists.
5. Mobile UI has heavy overlapping in LaTeX Studio and other feature apps.
6. After logging in, the files popup does not appear immediately and looks buggy/distorted.
7. Compiling valid LaTeX files gets stuck in an infinite loop / never compiles and hits Gateway Timeout (504).

## Task Checklist
- [x] **Task 1 (Items #1 & #7 — Fix LaTeX compilation speed, Gateway Timeout & infinite loop)**
  - [x] `crates/pdf-studio-api/src/latex_handler.rs`: Added bounded in-memory PDF `SUCCESS_CACHE` (SHA-256 of `tex` + `files`, 10m TTL, max 24 entries), tightened `COMPILE_TIMEOUT` to 30s and `detect_engine` cache to 600s, configured `remote_client()` with 8s connect / 28s request timeout, removed `"force": true` from ytotech payload, and stopped retrying timeouts with a slower compiler (only switches `pdflatex` -> `xelatex` on `needs_unicode_engine`).
  - [x] `crates/pdf-studio-web/src/tools/latex_studio.rs`: Updated `compile_latex_source` to return immediately on `/api/latex-compile` non-404/405 errors (including 502/503/504) instead of double-hitting `FALLBACK_TEX_URL`, added 35s client `AbortController` timeout + stale compile superseding via `compile_seq`, added `compute_compile_signature` + `last_compiled_sig` to skip redundant auto-compiles, prevented `pending_auto_compile` infinite retry loop after errors/timeouts, and bumped auto-compile debounce to 1200ms.
- [x] **Task 2 (Items #2 & #3 — Move `Sync` into account menu & `Auto` into Settings only)**
  - [x] `crates/pdf-studio-web/src/tools/latex_studio.rs`: Removed `Auto` and `Sync` buttons from `.latex-toolbar-actions`; moved `#btn-latex-sync` toggle inside `.account-menu-popover` -> `.account-menu-actions` (default ON via `get_latex_sync_mode()` in `storage.rs`); cleared pending auto-compile timer when `LATEX_AUTOCOMPILE_EVENT` disables auto-compile.
  - [x] Verified `crates/pdf-studio-web/src/components/settings_modal.rs` already exposes `set_latex_autocompile(true/false)` dispatching `LATEX_AUTOCOMPILE_EVENT`.
- [ ] **Task 3 (Item #4 — Fix LaTeX Assistant when compilation error persists)**
  - [ ] Inspect `crates/pdf-studio-api/src/latex_repair_handler.rs`, `crates/pdf-studio-core/src/latex_repair.rs`, and `LaTeXRepairAssistant` in `crates/pdf-studio-web/src/tools/latex_studio.rs` to fix persistent-error repair handling, state updates, and re-analysis behavior.
- [ ] **Task 4 (Item #5 — Fix mobile UI overlapping in LaTeX Studio & other feature apps)**
  - [ ] Inspect responsive CSS under `crates/pdf-studio-web/styles/` and app shell/toolbars to eliminate overlapping headers, toolbars, panes, and modals on narrow viewports.
- [ ] **Task 5 (Item #6 — Fix post-login files popup delay & visual distortion)**
  - [ ] Inspect auth state transition and files/workspace popup/sidebar rendering in `crates/pdf-studio-web/src/supabase.rs`, `latex_studio.rs`, and CSS so cloud files load/display immediately and cleanly after login.

## Changes & Verification
- Modified files:
  - `crates/pdf-studio-api/src/latex_handler.rs`: `COMPILE_TIMEOUT`, `detect_engine`, `remote_client`, `compile_remote`, `compile_latex` (`SUCCESS_CACHE`).
  - `crates/pdf-studio-web/src/tools/latex_studio.rs`: `compute_compile_signature`, `compile_latex_source`, `run_compile_impl`, `schedule_auto_compile`, `LATEX_AUTOCOMPILE_EVENT` listener/cleanup, `.account-menu-actions` (`#btn-latex-sync`), `.latex-toolbar-actions` (removed `Auto` & `Sync`).
- Latest check: `cargo` unavailable in sandbox; `git diff --check` passed (0 errors). Local/CI `cargo check` required.
