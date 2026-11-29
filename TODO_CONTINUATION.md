## Goal & Requirements
Complete the Cloudflare Workers Free migration of PDF Studio on a working branch. Remove Vercel-only deployment adapters and dependencies, preserve the native Rust server for local/private use, and leave the existing deployment untouched until verification. Never route private documents through a public compiler.

## Task Checklist
- [x] Task 1: Create Cloudflare Workers static-assets config, Rust/WASM build entry point, health endpoint, and explicit not-yet-migrated API responses.
- [ ] Task 2: Port and validate API endpoints and review security headers, Supabase, and Cloudflare free-tier limits before production use.
  - [x] Harden the draft Worker API boundary and add static response headers plus the per-file asset limit check (`workers/index.mjs`, `workers/_headers`, `wrangler.jsonc`, `scripts/build-cloudflare.sh`).
  - [x] Port Gemini analysis, chapter-title detection, and handwriting transcription in `workers/gemini.mjs` and `workers/index.mjs` using existing per-request Gemini keys, with no Vercel credentials.
  - [ ] Verify Gemini response contracts and payload size on deployed Workers Free with non-sensitive fixtures. Check the actual project quota in Google AI Studio; do not enable billing for a free-only deployment.
  - [ ] Prototype a self-contained, browser-local TeX engine with locally served format files/packages, then port repair with real compile verification. Review package support, isolation, and asset sizes before enabling either LaTeX route. Do not use a public compiler.
  - [ ] Validate the WASM artifact and Workers Free limits, then allowlist the Cloudflare origin and smoke-test Supabase auth and API behavior before any cutover.
- [x] Task 3: Remove Vercel-only entry points, config, adapter, root package, and obsolete lockfile entries; keep standalone Axum and the native compiler.
- [x] Task 4: Document staging setup and gate production on verification. Enforce Workers Free per-file and asset-count limits in the build script, and disable native public compiler fallback unless explicitly opted in.
- [x] Task 5: Opened draft PR #159 from `v0/cloudflare-free-cutover-prep` into `v0/cloudflare-free`; existing deployments were not changed.

## Changes & Verification
- Added `wrangler.jsonc`, `workers/index.mjs`, and `scripts/build-cloudflare.sh` on branch `v0/cloudflare-free`.
- The draft is not production-ready. LaTeX compilation and repair still return HTTP 501; the Rust repair flow calls the native compiler to validate edits. Do not replace it with unverified AI edits or forward private documents to a public compiler.
- `git diff --check` passed before the first push. The optional WASM build was started accidentally and cancelled; it is unverified. No Cloudflare deployment was run.
- Follow-up on `v0/cloudflare-free-api-boundary`: `workers/index.mjs` keeps health separate from readiness and gives known pending routes 501, unknown API paths 404, and unsupported methods 405. API responses are non-cacheable and have baseline security headers. `wrangler.jsonc` reserves `/api` and `/api/*` ahead of the SPA.
- `workers/_headers` and `scripts/build-cloudflare.sh` preserve baseline static headers and service-worker revalidation and reject individual assets over 25 MiB. Workers Free also limits each version to 20,000 assets, and each invocation to 10 ms CPU; Cloudflare Containers require Workers Paid.
- The existing WASM auth client derives redirects from the current browser origin. Set `VITE_SUPABASE_URL` and `VITE_SUPABASE_ANON_KEY` in Cloudflare's build environment and allowlist the exact Cloudflare frontend URL in Supabase before auth verification. Do not add production credentials to source or change the existing Vercel redirect setup.
- `workers/gemini.mjs` implements the three document AI POST routes with per-request Gemini keys from Settings, a 2 MiB JSON limit, fixed Google endpoints, bounded retries, and no key logging or server-key fallback. `workers/index.mjs` preserves the response model header. The two Flash-Lite models support the Gemini Free tier, but quota is per Google project. Google may use Free-tier inputs to improve its products; verify only with non-sensitive content.
- Prior verification: the Node module-load syntax check passed for `workers/index.mjs` and its Gemini import. This turn: removed Vercel-only deploy files from the migration branch and disabled the native server’s implicit public compiler fallback. `git diff --check` passed. Cargo and Wrangler are not installed in this workspace; no Rust check, WASM build, or deployment was run.
- WasmTeX 0.1.1’s upstream manifest lists `busytex.wasm` (27,501,925 bytes), `core.data` (53,619,216 bytes), and `academic.data` (496,587,321 bytes), each above Cloudflare’s 25 MiB per-asset limit. Do not ship that layout directly. Next: verify a same-origin, size-compatible private TeX asset layout and real compile-verified repair; then run staging smoke tests with non-sensitive files.
