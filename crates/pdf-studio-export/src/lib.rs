pub mod docx_writer;
pub mod pdf_writer;
pub mod zip_writer;

#[cfg(test)]
mod tests {
    use super::docx_writer::{build_docx_bytes, build_docx_with_images_bytes, DocxBlock, DocxImageBlock};
    use super::pdf_writer::{build_pdf_from_pages, PdfBookmark, PdfImagePage};
    use super::zip_writer::{crc32_ieee, ZipBuilder};

    #[test]
    fn crc32_matches_standard_ieee_check_value() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn builds_valid_pkzip_and_docx_archive() {
        let mut zip = ZipBuilder::new();
        zip.add_file("q1.txt", b"Question 1".to_vec());
        let bytes = zip.finish();
        assert_eq!(&bytes[0..4], b"PK\x03\x04");
        assert!(bytes.windows(4).any(|w| w == b"PK\x05\x06"));

        let docx = build_docx_bytes(
            "Extracted Questions",
            &[DocxBlock {
                heading: Some("Question 1".to_string()),
                paragraphs: vec!["Solve x^2 + 2x + 1 = 0 & verify <roots>.".to_string()],
                page_break_after: false,
            }],
        );
        assert_eq!(&docx[0..4], b"PK\x03\x04");
        assert!(docx.len() > 400);

        let img_docx = build_docx_with_images_bytes(
            "Scanned Pages",
            &[DocxImageBlock {
                heading: Some("Page 1".to_string()),
                caption: Some("SuperScan enhanced".to_string()),
                jpeg_bytes: vec![0xFF, 0xD8, 0xFF, 0xD9],
                width_px: 1200,
                height_px: 1600,
                page_break_after: false,
            }],
        );
        assert_eq!(&img_docx[0..4], b"PK\x03\x04");
        assert!(img_docx.len() > 600);
    }

    #[test]
    fn builds_valid_pdf_1_4_with_jpeg_xobject_and_bookmarks() {
        let rgba = vec![245u8; 32 * 32 * 4];
        let page = PdfImagePage::from_rgba(&rgba, 32, 32, 595.28, 841.89, 88).expect("rgba page");
        let pdf = build_pdf_from_pages(
            &[page],
            &[PdfBookmark {
                title: "Chapter 1: Mechanics".to_string(),
                page_index: 0,
            }],
        );
        let text_lossy = String::from_utf8_lossy(&pdf);
        assert!(pdf.starts_with(b"%PDF-1.4\n"));
        assert!(text_lossy.contains("/Type /Catalog"));
        assert!(text_lossy.contains("/Type /Outlines"));
        assert!(text_lossy.contains("Chapter 1: Mechanics"));
        assert!(text_lossy.ends_with("%%EOF\n"));
    }
}
