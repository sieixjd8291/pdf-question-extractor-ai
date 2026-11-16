use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BookChapterEntry {
    pub chapter_index: usize,
    pub chapter_title: String,
    pub start_page: Option<u32>,
    pub end_page: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BookMappingExport {
    pub book_title: String,
    pub total_discovered_chapters: usize,
    pub chapters: Vec<BookChapterEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterHeadingCandidate {
    pub physical_page: u32,
    pub raw_title: String,
    pub confidence: f32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocLineHit {
    pub title: String,
    pub printed_page: u32,
}

struct CompiledBookRegexes {
    openers: Vec<(Regex, f32)>,
    toc_start: Regex,
    toc_dotted: Regex,
    toc_numbered: Regex,
}

fn book_regexes() -> &'static CompiledBookRegexes {
    static RE: OnceLock<CompiledBookRegexes> = OnceLock::new();
    RE.get_or_init(|| {
        let opener_specs = [
            (r"(?i)^\s*CHAPTER\s+([0-9]{1,4}|[IVXLCDM]{1,8}|ONE|TWO|THREE|FOUR|FIVE|SIX|SEVEN|EIGHT|NINE|TEN|ELEVEN|TWELVE)(?:[\.\:\-\s—–]+(.*))?$", 0.98f32),
            (r"(?i)^\s*Ch(?:ap)?\.?\s*([0-9]{1,4}|[IVXLCDM]{1,8})(?:[\.\:\-\s—–]+(.*))?$", 0.95),
            (r"(?i)^\s*UNIT\s*[\-\:]?\s*([0-9]{1,3}|[IVXLCDM]{1,8}|ONE|TWO|THREE|FOUR|FIVE|SIX|SEVEN|EIGHT)(?:[\.\:\-\s—–]+(.*))?$", 0.96),
            (r"(?i)^\s*(?:PART|BOOK|SECTION|MODULE|ACT|TOPIC|LESSON)\s+([0-9]{1,3}|[IVXLCDM]{1,8}|ONE|TWO|THREE|FOUR|FIVE|SIX)(?:[\.\:\-\s—–]+(.*))?$", 0.93),
            (r"^\s*([0-9]{1,2})\.\s+([A-Z][A-Za-z0-9\s,\(\)–—\-]{3,80})$", 0.90),
            (r"(?i)^\s*(PROLOGUE|PREFACE|INTRODUCTION|FOREWORD|EPILOGUE|CONCLUSION|APPENDIX(?:\s+[A-Z0-9]+)?|BIBLIOGRAPHY|REFERENCES|GLOSSARY|INDEX)(?:[\.\:\-\s—–]+(.*))?$", 0.94),
        ];
        let openers = opener_specs
            .into_iter()
            .map(|(pat, conf)| (Regex::new(pat).expect("valid opener regex"), conf))
            .collect();

        CompiledBookRegexes {
            openers,
            toc_start: Regex::new(
                r"(?i)^\s*(?:TABLE\s+OF\s+CONTENTS|CONTENTS|BRIEF\s+CONTENTS|DETAILED\s+CONTENTS|COURSE\s+CONTENTS|INDEX\s+OF\s+CHAPTERS|CONTENTS\s+AT\s+A\s+GLANCE)\s*$",
            )
            .expect("valid toc_start"),
            toc_dotted: Regex::new(r"^(.*?)(?:\.{2,}|\s{3,}|\t+)\s*([0-9]{1,4})\s*$")
                .expect("valid toc_dotted"),
            toc_numbered: Regex::new(
                r"^([0-9]{1,2}\.?\s+[A-Za-z][A-Za-z0-9\s,\(\)\-:]{2,80}?)\s+([0-9]{1,4})\s*$",
            )
            .expect("valid toc_numbered"),
        }
    })
}

pub fn is_toc_header_line(line: &str) -> bool {
    book_regexes().toc_start.is_match(line.trim())
}

pub fn detect_chapter_opener_line(line: &str) -> Option<(String, f32)> {
    let trimmed = line.trim();
    if trimmed.len() < 4 || trimmed.len() > 140 {
        return None;
    }
    for (re, conf) in &book_regexes().openers {
        if re.is_match(trimmed) {
            return Some((trimmed.split_whitespace().collect::<Vec<_>>().join(" "), *conf));
        }
    }
    None
}

pub fn parse_toc_entry_line(line: &str) -> Option<TocLineHit> {
    let trimmed = line.trim();
    if trimmed.len() < 4 || trimmed.len() > 180 {
        return None;
    }
    let rx = book_regexes();
    for re in [&rx.toc_dotted, &rx.toc_numbered] {
        if let Some(caps) = re.captures(trimmed) {
            let raw_title = caps.get(1)?.as_str().trim().trim_end_matches('.').trim();
            let page: u32 = caps.get(2)?.as_str().parse().ok()?;
            if raw_title.len() >= 3 && page >= 1 && page <= 5000 {
                return Some(TocLineHit {
                    title: raw_title.to_string(),
                    printed_page: page,
                });
            }
        }
    }
    None
}

/// Computes robust median `(physical_page - printed_page)` offset and resolves `end_page` spans.
pub fn resolve_chapters_from_toc_hits(
    book_title: &str,
    hits: &[TocLineHit],
    observed_offsets: &[(u32, u32)], // (printed, physical)
    total_pages: u32,
) -> BookMappingExport {
    let median_offset: i32 = if observed_offsets.is_empty() {
        0
    } else {
        let mut diffs: Vec<i32> = observed_offsets
            .iter()
            .map(|&(pr, ph)| (ph as i32) - (pr as i32))
            .collect();
        diffs.sort_unstable();
        diffs[diffs.len() / 2]
    };

    let mut chapters: Vec<BookChapterEntry> = hits
        .iter()
        .enumerate()
        .map(|(idx, h)| {
            let phys = ((h.printed_page as i32) + median_offset).clamp(1, total_pages.max(1) as i32)
                as u32;
            BookChapterEntry {
                chapter_index: idx + 1,
                chapter_title: h.title.clone(),
                start_page: Some(phys),
                end_page: None,
            }
        })
        .collect();

    for i in 0..chapters.len() {
        let start = chapters[i].start_page.unwrap_or(1);
        let end = if i + 1 < chapters.len() {
            let next_start = chapters[i + 1].start_page.unwrap_or(start);
            if next_start > start {
                next_start - 1
            } else {
                start
            }
        } else {
            total_pages.max(start)
        };
        chapters[i].end_page = Some(end);
    }

    BookMappingExport {
        book_title: if book_title.trim().is_empty() {
            "Untitled Book".to_string()
        } else {
            book_title.trim().to_string()
        },
        total_discovered_chapters: chapters.len(),
        chapters,
    }
}

pub fn format_book_mapping_to_json(mapping: &BookMappingExport) -> String {
    serde_json::to_string_pretty(mapping).unwrap_or_else(|_| "{}".to_string())
}
