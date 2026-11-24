pub mod edge_detector;
pub mod eraser;
pub mod filters;
pub mod warp;

#[cfg(test)]
mod tests {
    use super::eraser::{apply_erase_strokes_rgba, EraseMode, ErasePoint, ScanEraseStroke};
    use super::filters::{enhance_rgba_pixels, ScanAdjustments, ScanFilterId};
    use super::warp::{is_sane_quad, warp_quad_rgba, Pt2, ScanQuad};

    #[test]
    fn filters_whiten_shadowed_paper_and_preserve_dark_ink() {
        let w = 64usize;
        let h = 64usize;
        // Shadowed gray-warm paper (195, 190, 180) with a dark ink block in center
        let mut base = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                let is_ink = (28..36).contains(&x) && (28..36).contains(&y);
                if is_ink {
                    base[i..i + 4].copy_from_slice(&[20, 22, 28, 255]);
                } else {
                    base[i..i + 4].copy_from_slice(&[195, 190, 180, 255]);
                }
            }
        }

        for filter in [ScanFilterId::Superscan, ScanFilterId::Magic, ScanFilterId::Gray] {
            let mut buf = base.clone();
            enhance_rgba_pixels(&mut buf, w, h, filter, ScanAdjustments::default());
            let corner_luma = buf[(10 * w + 10) * 4];
            let ink_luma = buf[(32 * w + 32) * 4];
            assert!(
                corner_luma > 225,
                "expected whitened paper for {filter:?}, got {corner_luma}"
            );
            assert!(
                ink_luma < 60,
                "expected preserved dark ink for {filter:?}, got {ink_luma}"
            );
        }

        // Original with neutral adjustments is an exact passthrough; with non-neutral adjustments it responds
        let mut orig_buf = base.clone();
        enhance_rgba_pixels(&mut orig_buf, w, h, ScanFilterId::Original, ScanAdjustments::default());
        assert_eq!(orig_buf, base, "Original at neutral must be untouched passthrough");

        let mut adj_buf = base.clone();
        enhance_rgba_pixels(
            &mut adj_buf,
            w,
            h,
            ScanFilterId::Original,
            ScanAdjustments {
                brightness: 75.0,
                contrast: 65.0,
                sharpen: 30.0,
                saturation: 50.0,
            },
        );
        assert!(
            adj_buf[(10 * w + 10) * 4] > base[(10 * w + 10) * 4],
            "Original with brightness boost must brighten pixels"
        );
    }

    #[test]
    fn superscan_preserves_colored_stamps_while_gray_outputs_neutral_monochrome() {
        let w = 64usize;
        let h = 64usize;
        let mut base = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                if (24..40).contains(&x) && (24..40).contains(&y) {
                    // Vivid blue stamp on shadowed paper
                    base[i..i + 4].copy_from_slice(&[25, 70, 210, 255]);
                } else {
                    base[i..i + 4].copy_from_slice(&[205, 203, 198, 255]);
                }
            }
        }
        let mut ss = base.clone();
        enhance_rgba_pixels(&mut ss, w, h, ScanFilterId::Superscan, ScanAdjustments::default());
        let p = (32 * w + 32) * 4;
        assert!(
            ss[p + 2] > ss[p] + 80,
            "SuperScan must preserve true blue stamp chroma, got RGB=({}, {}, {})",
            ss[p],
            ss[p + 1],
            ss[p + 2]
        );

        let mut gr = base;
        enhance_rgba_pixels(&mut gr, w, h, ScanFilterId::Gray, ScanAdjustments::default());
        assert_eq!(gr[p], gr[p + 1]);
        assert_eq!(gr[p + 1], gr[p + 2]);
    }

    #[test]
    fn paper_model_eraser_removes_dark_stain_and_restores_cleanly() {
        let w = 48usize;
        let h = 48usize;
        let mut img = vec![242u8; w * h * 4];
        for px in img.chunks_exact_mut(4) {
            px[3] = 255;
        }
        // Paint a dark stain at center (24, 24)
        for y in 22..=26 {
            for x in 22..=26 {
                let i = (y * w + x) * 4;
                img[i..i + 3].copy_from_slice(&[15, 15, 15]);
            }
        }
        let before_erase = img.clone();

        let erase_stroke = ScanEraseStroke {
            pts: vec![ErasePoint {
                x: 0.5,
                y: 0.5,
                r: 0.12,
                feather: None,
            }],
            mode: Some(EraseMode::Erase),
            feather: None,
        };
        apply_erase_strokes_rgba(&mut img, None, w, h, &[erase_stroke]);
        let center_after_erase = img[(24 * w + 24) * 4];
        assert!(
            center_after_erase > 230,
            "expected stain filled with surrounding paper (~242), got {center_after_erase}"
        );

        let restore_stroke = ScanEraseStroke {
            pts: vec![ErasePoint {
                x: 0.5,
                y: 0.5,
                r: 0.12,
                feather: None,
            }],
            mode: Some(EraseMode::Restore),
            feather: None,
        };
        apply_erase_strokes_rgba(&mut img, Some(&before_erase), w, h, &[restore_stroke]);
        let center_restored = img[(24 * w + 24) * 4];
        assert!(center_restored < 30, "expected stain restored, got {center_restored}");
    }

    #[test]
    fn quad_validation_and_perspective_warp_succeed() {
        let quad = ScanQuad {
            tl: Pt2 { x: 0.05, y: 0.05 },
            tr: Pt2 { x: 0.95, y: 0.05 },
            br: Pt2 { x: 0.95, y: 0.95 },
            bl: Pt2 { x: 0.05, y: 0.95 },
        };
        assert!(is_sane_quad(&quad));
        let src = vec![200u8; 40 * 40 * 4];
        let (out, ow, oh) = warp_quad_rgba(&src, 40, 40, &quad, None);
        assert_eq!(ow, 36);
        assert_eq!(oh, 36);
        assert_eq!(out.len(), ow * oh * 4);
    }

    const SCANNER_FIXTURE_WIDTH: usize = 320;
    const SCANNER_FIXTURE_HEIGHT: usize = 260;

    fn scanner_fixture(color_at: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        (0..SCANNER_FIXTURE_HEIGHT)
            .flat_map(|y| (0..SCANNER_FIXTURE_WIDTH).flat_map(|x| color_at(x, y)).collect::<Vec<_>>())
            .collect()
    }

    fn check_scanner_bounds(quad: ScanQuad, left: usize, top: usize, right: usize, bottom: usize) {
        let w = SCANNER_FIXTURE_WIDTH as f32;
        let h = SCANNER_FIXTURE_HEIGHT as f32;
        for (point, x, y) in [
            (quad.tl, left, top),
            (quad.tr, right, top),
            (quad.br, right, bottom),
            (quad.bl, left, bottom),
        ] {
            assert!((point.x * w - x as f32).abs() < 8.0, "{quad:?}");
            assert!((point.y * h - y as f32).abs() < 8.0, "{quad:?}");
        }
    }

    #[test]
    fn camera_crop_finds_a_sheet_and_leaves_blank_frames_uncropped() {
        use super::edge_detector::detect_camera_crop_rgba;

        let sheet = scanner_fixture(|x, y| {
            if (70..250).contains(&x) && (34..226).contains(&y) {
                [240, 237, 232, 255]
            } else {
                [45, 35, 30, 255]
            }
        });
        let found = detect_camera_crop_rgba(&sheet, SCANNER_FIXTURE_WIDTH, SCANNER_FIXTURE_HEIGHT);
        assert!(found.confident && !found.is_two_page, "{found:?}");
        check_scanner_bounds(found.full_quad, 70, 34, 250, 226);

        let blank = scanner_fixture(|_, _| [210, 210, 210, 255]);
        let found = detect_camera_crop_rgba(&blank, SCANNER_FIXTURE_WIDTH, SCANNER_FIXTURE_HEIGHT);
        assert!(!found.confident && found.single_quad.is_none(), "{found:?}");
    }

    #[test]
    fn scanner_keeps_both_facing_pages_in_one_crop() {
        let rgba = scanner_fixture(|x, y| {
            if (40..280).contains(&x) && (52..208).contains(&y) && !(154..166).contains(&x) {
                [240, 237, 232, 255]
            } else {
                [45, 35, 30, 255]
            }
        });
        let found = super::edge_detector::detect_scanner_crop_rgba(&rgba, SCANNER_FIXTURE_WIDTH, SCANNER_FIXTURE_HEIGHT);
        assert!(found.confident && found.is_two_page, "{found:?}");
        check_scanner_bounds(found.full_quad, 40, 52, 280, 208);
    }

    #[test]
    fn scanner_does_not_treat_a_wide_sheet_with_a_printed_rule_as_a_spread() {
        let rgba = scanner_fixture(|x, y| {
            if (158..162).contains(&x) && (104..147).contains(&y) {
                [40, 40, 38, 255]
            } else if (40..280).contains(&x) && (52..208).contains(&y) {
                [240, 237, 232, 255]
            } else {
                [45, 35, 30, 255]
            }
        });
        let found = super::edge_detector::detect_scanner_crop_rgba(&rgba, SCANNER_FIXTURE_WIDTH, SCANNER_FIXTURE_HEIGHT);
        assert!(found.confident && !found.is_two_page, "{found:?}");
        check_scanner_bounds(found.full_quad, 40, 52, 280, 208);
    }

    #[test]
    fn scanner_isolates_centered_page_from_adjacent_paper_and_tools() {
        let rgba = scanner_fixture(|x, y| {
            let page = (76..230).contains(&x) && (38..224).contains(&y);
            let adjacent_paper = x >= 246 && (55..196).contains(&y);
            let tool = (258..274).contains(&x) && (113..180).contains(&y);
            if tool {
                [33, 31, 34, 255]
            } else if page || adjacent_paper {
                [240, 237, 232, 255]
            } else {
                [45, 35, 30, 255]
            }
        });
        let found = super::edge_detector::detect_scanner_crop_rgba(&rgba, SCANNER_FIXTURE_WIDTH, SCANNER_FIXTURE_HEIGHT);
        assert!(found.confident && !found.is_two_page, "{found:?}");
        check_scanner_bounds(found.full_quad, 76, 38, 230, 224);
    }

    #[test]
    fn scanner_detects_open_notebook_with_dark_figure_and_excludes_overlapping_sheet_with_scissors() {
        let rgba = scanner_fixture(|x, y| {
            let top_clutter_strip = (128..216).contains(&x) && (8..18).contains(&y);
            let left_page = (14..128).contains(&x) && (36..244).contains(&y);
            let dark_chart = (22..120).contains(&x) && (105..232).contains(&y);
            let spine = (128..132).contains(&x) && (36..244).contains(&y);
            let right_page = (132..248).contains(&x) && (36..244).contains(&y);
            let seam_shadow = (248..251).contains(&x) && (46..238).contains(&y);
            let loose_sheet = (251..308).contains(&x) && (46..238).contains(&y);
            let scissors = (262..298).contains(&x) && (135..222).contains(&y);
            if scissors {
                [26, 26, 30, 255]
            } else if dark_chart {
                [46, 49, 54, 255]
            } else if spine {
                [116, 114, 112, 255]
            } else if seam_shadow {
                [156, 154, 150, 255]
            } else if right_page {
                [238, 236, 231, 255]
            } else if left_page {
                [202, 201, 197, 255]
            } else if loose_sheet || top_clutter_strip {
                [232, 230, 225, 255]
            } else {
                [52, 42, 34, 255]
            }
        });
        let found = super::edge_detector::detect_scanner_crop_rgba(&rgba, SCANNER_FIXTURE_WIDTH, SCANNER_FIXTURE_HEIGHT);
        assert!(found.confident && found.is_two_page, "{found:?}");
        check_scanner_bounds(found.full_quad, 14, 36, 248, 244);
        let single = found.single_quad.expect("expected isolated single-page target");
        check_scanner_bounds(single, 130, 36, 248, 244);
    }
}
