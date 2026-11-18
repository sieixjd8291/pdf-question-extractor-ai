# CamScanner crop work

1. Implemented the first detector sub-step. `crates/pdf-studio-cv/src/edge_detector.rs` now ranks CamScanner spread candidates using a supported outer contour and a sustained gutter between paper regions. `crates/pdf-studio-web/src/tools/cam_scanner.rs` uses the new detector and continues to crop with its unified quadrilateral. Other detector consumers retain the prior selection strategy.
2. Next: improve single-page target ranking in `crates/pdf-studio-cv/src/edge_detector.rs` and add regressions for a facing spread, a wide single page, and a page with adjacent clutter. In `crates/pdf-studio-web/src/tools/cam_scanner.rs`, use detector confidence and mode in feedback and constrain snapping to the selected crop edges.

Validation: `git diff --check` passed for the code changes. `cargo check -p pdf-studio-cv` could not start because Cargo is not installed in the workspace. The new heuristics have not been validated on real captures.
