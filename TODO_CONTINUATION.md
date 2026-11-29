## Goal & Requirements
Prepare a separate, deliberately incomplete Cloudflare Workers Free migration PR for PDF Studio without changing the Vercel deployment. Keep free hosting mandatory; never route private PDFs through a public compiler.

## Task Checklist
- [x] Task 1: Create Cloudflare Workers static-assets config, Rust/WASM build entry point, health endpoint, and explicit not-yet-migrated API responses.
- [ ] Task 2: Port and validate API endpoints and review security headers, Supabase, and Cloudflare free-tier limits before production use.
- [ ] Task 3: Set Cloudflare Workers Builds configuration, finish free-tier validation, and decide deployment cutover.

## Changes & Verification
- Added `wrangler.jsonc`, `workers/index.mjs`, and `scripts/build-cloudflare.sh` on branch `v0/cloudflare-free`.
- APIs intentionally return HTTP 501 except health; do not merge as a completed migration or use for production. Native server-side TeX is not migrated.
- Run the permitted `git diff --check`; commit/push this branch and open a draft PR against `rust-branch`. No Cloudflare account credentials or deployment are required here.
- Resume at Task 2 in the new chat/account after inspecting the open PR.
