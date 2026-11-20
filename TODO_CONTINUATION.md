# TODO Continuation

## Goal & Exact Issue
1. **Auto-compile bug in LaTeX Studio**: Auto-compile is enabled by default, yet opening a project, selecting a file, or switching between files does not automatically compile — the preview continues to show "No PDF yet.".
2. **LaTeX Studio compilation error**: User reported a compilation error in LaTeX Studio, but the error text/log was not attached in the prompt (only the budget note was attached). Needs user's error text/log (or check output) to diagnose and fix.

## Task Checklist
- [x] Task 1: Fix LaTeX Studio auto-compile on project open, file selection, and file switching (`crates/pdf-studio-web/src/tools/latex_studio.rs`)
  - [x] Ensure `compile_target_location` compiles the selected standalone `.tex` file (containing `\documentclass`) when no explicit `main_file_id` is pinned, while preserving pinned `main_file_id` and partial-file fallback to `resolve_main_file_id`.
  - [x] Replace the one-shot mount `Effect` with a reactive `Effect` watching `(opened_project_id, active_file_id, compile_target_file_id, auto_compile)` so opening a project, switching files, or enabling auto-compile triggers `run_compile_quiet()` (cancelling stale timers/in-flight compiles on target switch).
  - [x] In `open_file`, trigger `run_compile_quiet()` if the already-active file is clicked while `auto_compile` is enabled and no PDF is generated yet, and prevent duplicate compile in `on_set_main`.
- [ ] Task 2: Diagnose and fix the reported LaTeX Studio compilation error once the exact error message/log is provided (`crates/pdf-studio-web/src/tools/latex_studio.rs`, `crates/pdf-studio-api/src/latex_handler.rs`).

## Changes & Verification
- Modified `crates/pdf-studio-web/src/tools/latex_studio.rs`: `compile_target_location`, auto-compile `Effect`, `open_file`, `on_set_main`.
- Verification: `cargo` unavailable in sandbox; `git diff --check` passed (exit 0). Local/CI `cargo check` still required.
