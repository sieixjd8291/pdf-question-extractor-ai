# TODO Continuation — Fix Silent ONNX Neural Model Failure & Verify Live Loading

## Goal & Exact Issue
After deploying `9ed2b2a`, the ONNX neural orientation model (`PP-LCNet_x1_0_doc_ori.onnx`) did not take effect (silently fell back to the old Rust heuristic), AND `cam_scanner.rs:1905` had a redundant trailing semicolon warning.
Diagnose the exact blocker (CSP in `vercel.json`, CORS/Xet redirect on Hugging Face, `onnxruntime-web` ESM export/WASM load, or `sw.js` interference), fix it cleanly, surface clear status/logging so we know for certain when the neural model is active vs fallback, and remove the `cam_scanner.rs:1905` warning.

## Task Checklist
- [x] **Task 1: Diagnose Why `__pdfStudioOrientBridge` Silently Fell Back**
  - [x] Inspected `vercel.json`, tested live HTTP/CORS headers on Hugging Face & `onnxruntime-web`, and verified `PP-LCNet_x1_0_doc_ori.onnx` already includes a final `Softmax` node in the ONNX graph — double-softmaxing probabilities capped max confidence at `0.475 < 0.58`, causing 100% of predictions to fall back to the old heuristic!
- [x] **Task 2: Fix Model Hosting/Loading, CSP, & ESM Bridge (`vercel.json`, `crates/pdf-studio-web/index.html`, `crates/pdf-studio-web/src/tools/cam_scanner.rs`)**
  - [x] Bundled `public/models/PP-LCNet_x1_0_doc_ori.onnx` (6.5 MB) directly into the repo with Trunk `copy-dir` and `/models/(.*)` immutable cache header in `vercel.json` (same-origin, zero CORS)
  - [x] Replaced `softmax4` with `toProbs4` (preserves already-softmaxed probabilities), switched to lighter `ort.wasm.min.mjs` with `proxy = false`, added `console.warn` on load error, and removed the redundant `;` warning at `cam_scanner.rs:1905`

## Changes & Verification
- Added: `public/models/PP-LCNet_x1_0_doc_ori.onnx`.
- Modified: `crates/pdf-studio-web/index.html`, `vercel.json`, `crates/pdf-studio-web/src/tools/cam_scanner.rs`.
