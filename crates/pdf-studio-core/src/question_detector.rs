//! Pure-Rust document question & sub-part boundary detector (`src/lib/documentQuestionDetector.ts` port).
//! Groups positioned PDF text items into coherent horizontal lines, suppresses exam headers/footers,
//! detects single-column vs two-column layouts, extracts numbered questions (`1.`, `Q1`, `Problem 1`,
//! `(1)`, Roman numerals, `Section A`), merges sub-parts (`(a)`, `(i)`), and computes `[ymin, xmin, ymax, xmax]`
//! boxes in normalized `0..=1000` coordinates.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextItemBounds {
    pub text: String,
    pub pixel_xmin: f64,
    pub pixel_ymin: f64,
    pub pixel_xmax: f64,
    pub pixel_ymax: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedQuestionBox {
    pub question_number_raw: String,
    pub normalized_index: u32,
    pub title_summary: String,
    pub box_2d: [i32; 4], // [ymin, xmin, ymax, xmax] in 0..=1000
    pub has_diagram: bool,
    #[serde(default)]
    pub diagram_types: Vec<String>,
    pub confidence: f64,
    #[serde(default)]
    pub sub_parts_detected: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageDetectionResult {
    pub page_number: u32,
    pub detected_layout: String,
    pub page_quality_score: f64,
    pub questions: Vec<DetectedQuestionBox>,
    #[serde(default)]
    pub page_warnings: Vec<String>,
}

#[derive(Debug, Clone)]
struct TextLine {
    text: String,
    norm_ymin: f64,
    norm_ymax: f64,
    norm_xmin: f64,
    norm_xmax: f64,
    pixel_xmin: f64,
    pixel_xmax: f64,
}

struct QuestionRegexes {
    p_numeric: Regex,
    p_q_prefix: Regex,
    p_problem: Regex,
    p_exercise: Regex,
    p_paren_num: Regex,
    p_roman: Regex,
    p_section: Regex,
    subpart: Regex,
}

fn question_regexes() -> &'static QuestionRegexes {
    static RE: OnceLock<QuestionRegexes> = OnceLock::new();
    RE.get_or_init(|| QuestionRegexes {
        p_numeric: Regex::new(r"(?i)^\s*(\d{1,3})[\.\)]\s+(.*)$").expect("valid p_numeric"),
        p_q_prefix: Regex::new(
            r"(?i)^\s*Q(?:uestion|ue)?\.?\s*(\d{1,3}|[A-Z])[\.\:\-\)]?\s*(.*)$",
        )
        .expect("valid p_q_prefix"),
        p_problem: Regex::new(r"(?i)^\s*Prob(?:lem)?\.?\s*(\d{1,3})[\.\:\-\)]?\s*(.*)$")
            .expect("valid p_problem"),
        p_exercise: Regex::new(r"(?i)^\s*(?:Exercise|Task)\s*(\d{1,3})[\.\:\-\)]?\s*(.*)$")
            .expect("valid p_exercise"),
        p_paren_num: Regex::new(r"(?i)^\s*\(([0-9]{1,3})\)\s+(.*)$").expect("valid p_paren_num"),
        p_roman: Regex::new(r"^\s*([IVXLCDM]{1,6})[\.\)]\s+(.*)$").expect("valid p_roman"),
        p_section: Regex::new(
            r"(?i)^\s*(?:Section|Part)\s+([A-Z0-9]+)\s*[:\-]\s*(?:Q|Question|Problem)?\s*(\d+)?\s*(.*)$",
        )
        .expect("valid p_section"),
        subpart: Regex::new(r"(?i)^\s*(?:\(([a-z]|[ivxlcdm]+)\)|([a-z]|[ivxlcdm]+)\))\s*(.*)$")
            .expect("valid subpart"),
    })
}

const HEADER_KEYWORDS: &[&str] = &[
    "university",
    "institute",
    "college",
    "department",
    "faculty",
    "paper name",
    "paper code",
    "semester",
    "subject",
    "module",
    "assignment",
    "examination",
    "midterm",
    "final exam",
    "test paper",
    "max marks",
    "full marks",
    "time allowed",
    "date:",
    "session:",
    "roll no",
    "reg no",
    "instructions",
    "answer all questions",
];

fn match_question_start(line_text: &str) -> Option<(String, String)> {
    let rx = question_regexes();
    if let Some(c) = rx.p_numeric.captures(line_text) {
        return Some((format!("{}.", &c[1]), c.get(2).map_or("", |m| m.as_str()).trim().to_string()));
    }
    if let Some(c) = rx.p_q_prefix.captures(line_text) {
        return Some((format!("Q{}", &c[1]), c.get(2).map_or("", |m| m.as_str()).trim().to_string()));
    }
    if let Some(c) = rx.p_problem.captures(line_text) {
        return Some((
            format!("Problem {}", &c[1]),
            c.get(2).map_or("", |m| m.as_str()).trim().to_string(),
        ));
    }
    if let Some(c) = rx.p_exercise.captures(line_text) {
        return Some((
            format!("Task {}", &c[1]),
            c.get(2).map_or("", |m| m.as_str()).trim().to_string(),
        ));
    }
    if let Some(c) = rx.p_paren_num.captures(line_text) {
        return Some((format!("({})", &c[1]), c.get(2).map_or("", |m| m.as_str()).trim().to_string()));
    }
    if let Some(c) = rx.p_roman.captures(line_text) {
        return Some((
            format!("{}.", c[1].to_uppercase()),
            c.get(2).map_or("", |m| m.as_str()).trim().to_string(),
        ));
    }
    if let Some(c) = rx.p_section.captures(line_text) {
        let sec = &c[1];
        let label = match c.get(2).filter(|m| !m.as_str().is_empty()) {
            Some(qnum) => format!("Section {sec} Q{}", qnum.as_str()),
            None => format!("Section {sec}"),
        };
        let rest = c.get(3).map_or("", |m| m.as_str()).trim().to_string();
        return Some((label, rest));
    }
    None
}

fn match_subpart(line_text: &str) -> Option<String> {
    let caps = question_regexes().subpart.captures(line_text)?;
    let tok = caps.get(1).or_else(|| caps.get(2))?.as_str();
    Some(format!("({tok})"))
}

fn is_header_line(text: &str, norm_ymin: f64) -> bool {
    if norm_ymin > 240.0 {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    HEADER_KEYWORDS.iter().any(|kw| lower.contains(kw))
}

fn is_footer_page_number(text: &str, norm_ymin: f64) -> bool {
    if norm_ymin < 915.0 {
        return false;
    }
    let trimmed = text.trim().trim_matches('-').trim();
    if trimmed.len() <= 4 && trimmed.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("page ") && lower.len() <= 16
}

fn group_items_into_lines(items: &[TextItemBounds], page_w: f64, page_h: f64) -> Vec<TextLine> {
    if items.is_empty() || page_w <= 1.0 || page_h <= 1.0 {
        return Vec::new();
    }
    let mut sorted: Vec<&TextItemBounds> = items
        .iter()
        .filter(|it| !it.text.trim().is_empty())
        .collect();
    sorted.sort_by(|a, b| {
        let dy = a.pixel_ymin - b.pixel_ymin;
        if dy.abs() > 6.0 {
            dy.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        } else {
            a.pixel_xmin
                .partial_cmp(&b.pixel_xmin)
                .unwrap_or(std::cmp::Ordering::Equal)
        }
    });

    struct Acc<'a> {
        items: Vec<&'a TextItemBounds>,
        px_xmin: f64,
        px_xmax: f64,
        px_ymin: f64,
        px_ymax: f64,
    }
    let mut lines: Vec<Acc<'_>> = Vec::new();
    for item in sorted {
        let item_cy = (item.pixel_ymin + item.pixel_ymax) * 0.5;
        let matched = lines.iter_mut().find(|line| {
            let line_cy = (line.px_ymin + line.px_ymax) * 0.5;
            (line_cy - item_cy).abs() < 10.0
                && (item.pixel_xmin <= line.px_xmax + page_w * 0.18
                    || line.px_xmin <= item.pixel_xmax + page_w * 0.18)
        });
        if let Some(line) = matched {
            line.px_xmin = line.px_xmin.min(item.pixel_xmin);
            line.px_xmax = line.px_xmax.max(item.pixel_xmax);
            line.px_ymin = line.px_ymin.min(item.pixel_ymin);
            line.px_ymax = line.px_ymax.max(item.pixel_ymax);
            line.items.push(item);
        } else {
            lines.push(Acc {
                items: vec![item],
                px_xmin: item.pixel_xmin,
                px_xmax: item.pixel_xmax,
                px_ymin: item.pixel_ymin,
                px_ymax: item.pixel_ymax,
            });
        }
    }

    lines
        .into_iter()
        .map(|mut acc| {
            acc.items.sort_by(|a, b| {
                a.pixel_xmin
                    .partial_cmp(&b.pixel_xmin)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let mut text = String::new();
            let mut prev_x: Option<f64> = None;
            for it in &acc.items {
                if let Some(px) = prev_x {
                    if it.pixel_xmin - px > 3.5 && !text.ends_with(' ') {
                        text.push(' ');
                    }
                }
                text.push_str(it.text.trim());
                prev_x = Some(it.pixel_xmax);
            }
            TextLine {
                text,
                norm_ymin: ((acc.px_ymin / page_h) * 1000.0).clamp(0.0, 1000.0),
                norm_ymax: ((acc.px_ymax / page_h) * 1000.0).clamp(0.0, 1000.0),
                norm_xmin: ((acc.px_xmin / page_w) * 1000.0).clamp(0.0, 1000.0),
                norm_xmax: ((acc.px_xmax / page_w) * 1000.0).clamp(0.0, 1000.0),
                pixel_xmin: acc.px_xmin,
                pixel_xmax: acc.px_xmax,
            }
        })
        .collect()
}

fn detect_two_column(lines: &[TextLine]) -> bool {
    if lines.len() < 6 {
        return false;
    }
    let left_only = lines
        .iter()
        .filter(|l| l.norm_xmax < 495.0 && l.norm_xmax - l.norm_xmin > 90.0)
        .count();
    let right_only = lines
        .iter()
        .filter(|l| l.norm_xmin > 505.0 && l.norm_xmax - l.norm_xmin > 90.0)
        .count();
    let spanning = lines
        .iter()
        .filter(|l| l.norm_xmin < 420.0 && l.norm_xmax > 580.0)
        .count();
    left_only >= 3 && right_only >= 3 && (left_only + right_only) > spanning * 2
}

fn extract_from_column(
    col_lines: &[TextLine],
    col_xmin_floor: i32,
    col_xmax_ceil: i32,
    start_index: u32,
) -> Vec<DetectedQuestionBox> {
    struct Span {
        label: String,
        summary_seed: String,
        start_idx: usize,
        end_idx: usize,
        sub_parts: Vec<String>,
    }
    let mut spans: Vec<Span> = Vec::new();

    for (idx, line) in col_lines.iter().enumerate() {
        if is_footer_page_number(&line.text, line.norm_ymin) {
            continue;
        }
        if spans.is_empty() && is_header_line(&line.text, line.norm_ymin) {
            continue;
        }
        if let Some((label, rest)) = match_question_start(&line.text) {
            if let Some(prev) = spans.last_mut() {
                prev.end_idx = idx.saturating_sub(1);
            }
            spans.push(Span {
                label,
                summary_seed: rest,
                start_idx: idx,
                end_idx: col_lines.len().saturating_sub(1),
                sub_parts: Vec::new(),
            });
        } else if let Some(sp) = match_subpart(&line.text) {
            if let Some(curr) = spans.last_mut() {
                if !curr.sub_parts.contains(&sp) {
                    curr.sub_parts.push(sp);
                }
            }
        }
    }

    let mut out = Vec::new();
    for (k, span) in spans.into_iter().enumerate() {
        let slice = &col_lines[span.start_idx..=span.end_idx.min(col_lines.len().saturating_sub(1))];
        if slice.is_empty() {
            continue;
        }
        let raw_ymin = slice
            .iter()
            .map(|l| l.norm_ymin)
            .fold(1000.0f64, f64::min);
        let mut raw_ymax = slice.iter().map(|l| l.norm_ymax).fold(0.0f64, f64::max);
        let raw_xmin = slice
            .iter()
            .map(|l| l.norm_xmin)
            .fold(1000.0f64, f64::min);
        let raw_xmax = slice.iter().map(|l| l.norm_xmax).fold(0.0f64, f64::max);

        // Check vertical whitespace gap between consecutive lines or before next question (diagram space)
        let mut max_internal_gap = 0.0f64;
        for pair in slice.windows(2) {
            let gap = pair[1].norm_ymin - pair[0].norm_ymax;
            if gap > max_internal_gap {
                max_internal_gap = gap;
            }
        }
        let next_start_y = col_lines
            .get(span.end_idx + 1)
            .map(|l| l.norm_ymin)
            .unwrap_or(940.0);
        let trailing_gap = next_start_y - raw_ymax;
        let has_diagram = max_internal_gap > 55.0 || trailing_gap > 85.0;
        if trailing_gap > 85.0 && trailing_gap < 360.0 {
            raw_ymax = (next_start_y - 12.0).max(raw_ymax);
        }

        let pad_y = 14;
        let pad_x = 20;
        let ymin = ((raw_ymin.floor() as i32) - pad_y).clamp(0, 990);
        let ymax = ((raw_ymax.ceil() as i32) + pad_y).clamp(ymin + 20, 1000);
        let xmin = ((raw_xmin.floor() as i32) - pad_x)
            .min(col_xmin_floor + 25)
            .clamp(col_xmin_floor, col_xmax_ceil - 40);
        let xmax = ((raw_xmax.ceil() as i32) + pad_x)
            .max(col_xmax_ceil - 25)
            .clamp(xmin + 40, col_xmax_ceil);

        let full_text = if !span.summary_seed.is_empty() {
            span.summary_seed
        } else {
            slice
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let summary: String = full_text.chars().take(96).collect();
        let title_summary = if full_text.chars().count() > 96 {
            format!("{}…", summary.trim_end())
        } else if summary.trim().is_empty() {
            format!("Question {}", start_index + k as u32)
        } else {
            summary
        };

        out.push(DetectedQuestionBox {
            question_number_raw: span.label,
            normalized_index: start_index + k as u32,
            title_summary,
            box_2d: [ymin, xmin, ymax, xmax],
            has_diagram,
            diagram_types: if has_diagram {
                vec!["figure".to_string()]
            } else {
                Vec::new()
            },
            confidence: 0.96,
            sub_parts_detected: span.sub_parts,
            warnings: Vec::new(),
        });
    }
    out
}

pub fn detect_questions_from_text_items(
    page_number: u32,
    width: u32,
    height: u32,
    items: &[TextItemBounds],
) -> PageDetectionResult {
    let lines = group_items_into_lines(items, width.max(1) as f64, height.max(1) as f64);
    if lines.is_empty() {
        return PageDetectionResult {
            page_number,
            detected_layout: "scanned-image".to_string(),
            page_quality_score: 0.85,
            questions: Vec::new(),
            page_warnings: vec![
                "No selectable PDF text layer on this page; falling back to vision detection."
                    .to_string(),
            ],
        };
    }

    let two_col = detect_two_column(&lines);
    let questions = if two_col {
        let mut left: Vec<TextLine> = lines
            .iter()
            .filter(|l| (l.pixel_xmin + l.pixel_xmax) * 0.5 < (width as f64) * 0.5)
            .cloned()
            .collect();
        let mut right: Vec<TextLine> = lines
            .iter()
            .filter(|l| (l.pixel_xmin + l.pixel_xmax) * 0.5 >= (width as f64) * 0.5)
            .cloned()
            .collect();
        left.sort_by(|a, b| {
            a.norm_ymin
                .partial_cmp(&b.norm_ymin)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        right.sort_by(|a, b| {
            a.norm_ymin
                .partial_cmp(&b.norm_ymin)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut q = extract_from_column(&left, 20, 495, 1);
        let next_idx = (q.len() as u32) + 1;
        q.extend(extract_from_column(&right, 505, 980, next_idx));
        q
    } else {
        extract_from_column(&lines, 25, 975, 1)
    };

    PageDetectionResult {
        page_number,
        detected_layout: if two_col {
            "two-column".to_string()
        } else {
            "single-column".to_string()
        },
        page_quality_score: 0.97,
        questions,
        page_warnings: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_numbered_questions_and_merges_subparts() {
        let items = vec![
            TextItemBounds {
                text: "UNIVERSITY OF SCIENCE — FINAL EXAMINATION".to_string(),
                pixel_xmin: 120.0,
                pixel_ymin: 40.0,
                pixel_xmax: 480.0,
                pixel_ymax: 60.0,
            },
            TextItemBounds {
                text: "1. Compute the eigenvalues of matrix A.".to_string(),
                pixel_xmin: 60.0,
                pixel_ymin: 140.0,
                pixel_xmax: 440.0,
                pixel_ymax: 160.0,
            },
            TextItemBounds {
                text: "(a) Find the characteristic polynomial.".to_string(),
                pixel_xmin: 80.0,
                pixel_ymin: 175.0,
                pixel_xmax: 410.0,
                pixel_ymax: 195.0,
            },
            TextItemBounds {
                text: "2. Prove the spectral theorem for symmetric operators.".to_string(),
                pixel_xmin: 60.0,
                pixel_ymin: 320.0,
                pixel_xmax: 500.0,
                pixel_ymax: 340.0,
            },
        ];
        let res = detect_questions_from_text_items(1, 600, 800, &items);
        assert_eq!(res.detected_layout, "single-column");
        assert_eq!(res.questions.len(), 2);
        assert_eq!(res.questions[0].question_number_raw, "1.");
        assert_eq!(res.questions[0].sub_parts_detected, vec!["(a)".to_string()]);
        assert!(res.questions[0].box_2d[0] > 100); // excluded header at y=40/800=50
        assert_eq!(res.questions[1].question_number_raw, "2.");
    }
}
