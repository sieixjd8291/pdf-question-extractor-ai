# CamScanner Brush Offset Fix — Resume

## Changes made
- `crates/pdf-studio-web/src/tools/cam_scanner.rs`: position the cleanup brush ring from the erase layer's top-left with border-box sizing and refresh its position after wheel zoom.
- `crates/pdf-studio-web/styles/ui.css`: set the source ring's origin to `(0, 0)` and use border-box sizing.
- `crates/pdf-studio-web/styles/tailwind.css`: sync the checked-in compiled CSS so stale `top/left: -100px` and `translate(-50%, -50%)` no longer offset the brush.

## Remaining
- Verify brush alignment in the CamScanner cleanup UI and run the appropriate Rust/WASM check when permitted. No builds or previews were run at the user's request.
