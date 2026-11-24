## Goal & Exact Issue
Make the `rust-branch` line of PDF Studio Rust-focused: remove tracked non-Rust programming source, replacing anything active before removal so builds, deployment, and features keep working. Keep necessary configuration, metadata, and runtime assets. The user explicitly requests no preview and limits this turn to $0.25; work only on Task 1 this turn.

## Task Checklist
- [x] Task 1: Audit entry points and remove obsolete non-Rust project scaffolding (`package.json`, deploy config, and build entry points).
- [ ] Task 2: Migrate active non-Rust build and browser code into Rust (`pdf-studio-xtask`, `pdf-studio-web/index.html`, any inline JavaScript); preserve deployment and client behavior. Keep only browser artifacts that truly need to be generated.
- [ ] Task 3: Review authored CSS and SQL, move or generate them from Rust where practical without breaking styling or migrations, and verify the remaining tracked files are Rust source or necessary manifest/config/data/assets.

## Changes & Verification
- Removed `package.json`: it contained only package metadata, with no scripts or dependencies. `vercel.json` has no framework preset and bypasses package installation; its active build still goes through `scripts/vercel-build.sh` to Cargo. Keep that script until Task 2 replaces its bootstrapping and caching behavior.
- Remaining non-Rust implementation inputs: Vercel shell bootstrap, Trunk HTML entry point, six CSS files, and three Supabase SQL files. Do not delete referenced files without replacing their behavior.
- Verification: `git diff --cached --check` passed for the manifest removal. No build or preview was run.
