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

/// Parses Roman numerals (`I`..`MMMCMXCIX`) commonly used in book front-matter pagination.
pub fn parse_roman_numeral(s: &str) -> Option<u32> {
    let clean = s.trim().to_ascii_uppercase();
    if clean.is_empty() || clean.len() > 12 {
        return None;
    }
    let val_of = |c: char| -> Option<u32> {
        match c {
            'I' => Some(1),
            'V' => Some(5),
            'X' => Some(10),
            'L' => Some(50),
            'C' => Some(100),
            'D' => Some(500),
            'M' => Some(1000),
            _ => None,
        }
    };
    let chars: Vec<char> = clean.chars().collect();
    let mut total = 0u32;
    for i in 0..chars.len() {
        let cur = val_of(chars[i])?;
        let next = chars.get(i + 1).and_then(|&c| val_of(c)).unwrap_or(0);
        if cur < next {
            total = total.saturating_sub(cur);
        } else {
            total += cur;
        }
    }
    (total > 0).then_some(total)
}

/// Calibrates the physical-minus-printed page offset by matching TOC entries against
/// detected body-page chapter opener headings (`calibrateTocOffsets` port).
pub fn calibrate_toc_offset(
    hits: &[TocLineHit],
    candidates: &[ChapterHeadingCandidate],
) -> i32 {
    let mut diffs: Vec<i32> = Vec::new();
    for hit in hits {
        let h_norm = hit.title.to_ascii_lowercase();
        for cand in candidates {
            let c_norm = cand.raw_title.to_ascii_lowercase();
            if c_norm.contains(&h_norm) || h_norm.contains(&c_norm) {
                let diff = (cand.physical_page as i32) - (hit.printed_page as i32);
                if (-60..=160).contains(&diff) {
                    diffs.push(diff);
                }
            }
        }
    }
    if diffs.is_empty() {
        return 0;
    }
    diffs.sort_unstable();
    diffs[diffs.len() / 2]
}

/// Ensures monotonically sorted, non-overlapping, gapless chapter page spans across `1..=total_pages`.
pub fn reconcile_chapter_boundaries(
    entries: &mut Vec<BookChapterEntry>,
    total_pages: u32,
) {
    entries.retain(|e| e.start_page.unwrap_or(0) >= 1);
    entries.sort_by_key(|e| e.start_page.unwrap_or(u32::MAX));
    let len = entries.len();
    for i in 0..len {
        entries[i].chapter_index = i + 1;
        let start = entries[i].start_page.unwrap_or(1).min(total_pages.max(1));
        entries[i].start_page = Some(start);
        let end = if i + 1 < len {
            let next_s = entries[i + 1].start_page.unwrap_or(start);
            next_s.saturating_sub(1).max(start)
        } else {
            total_pages.max(start)
        };
        entries[i].end_page = Some(end);
    }
}

/// Parses an imported chapter mapping JSON document (`_chapter_map.json` or `book_chapters_map.json`).
pub fn parse_imported_book_mapping_json(raw: &str, fallback_total_pages: u32) -> Result<BookMappingExport, String> {
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid JSON file: {e}"))?;
    let book_title = val
        .get("book_title")
        .or_else(|| val.get("bookTitle"))
        .and_then(|v| v.as_str())
        .unwrap_or("Imported Book")
        .to_string();
    let arr = val
        .get("chapters")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "JSON does not contain a `chapters` array.".to_string())?;

    let mut chapters = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let title = item
            .get("chapter_title")
            .or_else(|| item.get("chapterTitle"))
            .or_else(|| item.get("title"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let start_p = item
            .get("start_page")
            .or_else(|| item.get("startPage"))
            .and_then(|v| v.as_u64())
            .map(|n| n as u32);
        let end_p = item
            .get("end_page")
            .or_else(|| item.get("endPage"))
            .and_then(|v| v.as_u64())
            .map(|n| n as u32);
        chapters.push(BookChapterEntry {
            chapter_index: item
                .get("chapter_index")
                .or_else(|| item.get("chapterIndex"))
                .and_then(|v| v.as_u64())
                .map(|n| n as usize)
                .unwrap_or(idx + 1),
            chapter_title: if title.is_empty() {
                format!("Chapter {}", idx + 1)
            } else {
                title
            },
            start_page: start_p,
            end_page: end_p.or_else(|| start_p.map(|s| s.max(fallback_total_pages.min(s)))),
        });
    }
    Ok(BookMappingExport {
        book_title,
        total_discovered_chapters: chapters.len(),
        chapters,
    })
}
