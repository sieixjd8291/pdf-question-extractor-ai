## Goal & Requirements
Prepare a separate, deliberately incomplete Cloudflare Workers Free migration PR for PDF Studio without changing the Vercel deployment. Keep free hosting mandatory; never route private PDFs through a public compiler.

## Task Checklist
- [x] Task 1: Create Cloudflare Workers static-assets config, Rust/WASM build entry point, health endpoint, and explicit not-yet-migrated API responses.
- [ ] Task 2: Port and validate API endpoints and review security headers, Supabase, and Cloudflare free-tier limits before production use.
  - [x] Harden the draft Worker API boundary and add static response headers plus the per-file asset limit check (`workers/index.mjs`, `workers/_headers`, `wrangler.jsonc`, `scripts/build-cloudflare.sh`).
  - [ ] Port Gemini analysis, chapter-title detection, and handwriting transcription without depending on Vercel credentials. Preserve existing response contracts and separately verify the AI provider's free quota.
  - [ ] Implement LaTeX repair and resolve compilation without public compilers or paid infrastructure; keep the endpoints disabled until verified.
  - [ ] Validate the WASM artifact and Workers Free limits, then allowlist the Cloudflare origin and smoke-test Supabase auth and API behavior before any cutover.
- [x] Task 3: Push this independent branch and open a draft PR against `rust-branch`.

## Changes & Verification
- Added `wrangler.jsonc`, `workers/index.mjs`, and `scripts/build-cloudflare.sh` on branch `v0/cloudflare-free`.
- APIs intentionally return HTTP 501 except health; do not merge as a completed migration or use for production. Native server-side TeX is not migrated.
- `git diff --check` passed before the first push. The optional WASM build was started accidentally and cancelled; it is unverified. No Cloudflare deployment was run.
- Follow-up on `v0/cloudflare-free-api-boundary`: `workers/index.mjs` keeps health separate from readiness and gives known pending routes 501, unknown API paths 404, and unsupported methods 405. API responses are non-cacheable and have baseline security headers. `wrangler.jsonc` reserves `/api` and `/api/*` ahead of the SPA.
- `workers/_headers` and `scripts/build-cloudflare.sh` preserve baseline static headers and service-worker revalidation and reject individual assets over 25 MiB. Workers Free also limits each version to 20,000 assets, and each invocation to 10 ms CPU; Cloudflare Containers require Workers Paid.
- The existing WASM auth client derives redirects from the current browser origin. Set `VITE_SUPABASE_URL` and `VITE_SUPABASE_ANON_KEY` in Cloudflare's build environment and allowlist the exact Cloudflare frontend URL in Supabase before auth verification. Do not add production credentials to source or change the existing Vercel redirect setup.
- Verification: `node --check workers/index.mjs` passed; no builds, browser checks, or deployment this turn. Next: port the Gemini endpoints, starting with `/api/detect-chapter-title` and the existing Rust contract in `crates/pdf-studio-api/src/ai_handlers.rs`.
