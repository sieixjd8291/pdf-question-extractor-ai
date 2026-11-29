## Goal & Requirements
Prepare a separate, deliberately incomplete Cloudflare Workers Free migration PR for PDF Studio without changing the Vercel deployment. Keep free hosting mandatory; never route private PDFs through a public compiler.

## Task Checklist
- [x] Task 1: Create Cloudflare Workers static-assets config, Rust/WASM build entry point, health endpoint, and explicit not-yet-migrated API responses.
- [ ] Task 2: Port and validate API endpoints and review security headers, Supabase, and Cloudflare free-tier limits before production use.
- [x] Task 3: Push this independent branch and open a draft PR against `rust-branch`.

## Changes & Verification
- Added `wrangler.jsonc`, `workers/index.mjs`, and `scripts/build-cloudflare.sh` on branch `v0/cloudflare-free`.
- APIs intentionally return HTTP 501 except health; do not merge as a completed migration or use for production. Native server-side TeX is not migrated.
- `git diff --check` passed before the first push. The optional WASM build was started accidentally and cancelled; it is unverified. No Cloudflare deployment was run.
- Resume at Task 2 in the draft PR from a new chat/account.
