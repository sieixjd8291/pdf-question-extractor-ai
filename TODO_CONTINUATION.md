# TODO Continuation — Fix Orientation & Auto-Crop Regressions

## Goal & Exact Issue
Screenshot `image.png` showed two issues after commit `64233ff`:
1. **Orientation regression (FIXED in Task 1)**: Upright Page 4 ("Solid Works") was falsely flipped 180° upside down because `ingest_raw_page_bytes` used `560` + `FilterType::Nearest` (aliasing thin strokes) and `strong_ltr_180`/`layout_ltr_180` flipped upright pages with centered titles/flowcharts/right-aligned dates.
2. **Auto-crop still truncates Page 4 to the tiny bright top strip (NEXT — Task 2)**: On `3.png`/`image.png`, the bright top band of the shadowed left page has `q_w ≈ 0.42, q_h ≈ 0.20` (`q_h / q_w ≈ 0.476`), which slipped past `q_h < q_w * 0.45`, and its lower edge sits across shadowed neutral paper rather than the dark blue desk.

## Task Checklist
- [x] **Task 1: Fix Analysis Quality & Stop False 180° Flips on Upright Pages**
  - [x] Restored `768` + `FilterType::Triangle` in `ingest_raw_page_bytes` and `decode_rotated_rgba` in `crates/pdf-studio-web/src/tools/cam_scanner.rs` (kept raw-byte preservation so import stays fast without full-res JPEG re-encode)
  - [x] Removed false-positive `strong_ltr_180`/`layout_ltr_180` triggers in `crates/pdf-studio-orient/src/lib.rs` and required `cand0.polarity < -0.10 && cand180.polarity > 0.08` for 180° flips
- [ ] **Task 2: Fix Bright-Strip Truncation on Shadowed Pages (`image.png` / `3.png`)**
  - [ ] Inspect `generate_segmentation_candidates` and `evaluate_quad_candidate` in `crates/pdf-studio-cv/src/edge_detector.rs`
  - [ ] Tighten sub-strip rejection in `detect_document_quad` (`area < 0.22 && (q_h < 0.32 || q_w < 0.32)`) and ensure shadowed neutral paper below a bright strip is segmented with the page rather than treated as background

## Changes & Verification
- Modified files (Task 1):
  - `crates/pdf-studio-web/src/tools/cam_scanner.rs` (`decode_rotated_rgba`, `ingest_raw_page_bytes`)
  - `crates/pdf-studio-orient/src/lib.rs` (`analyze_image_orientation` horizontal 0° vs 180° gate)
- Latest verification: running `git diff --check` (`cargo` unavailable in sandbox).
