use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub const LATEX_REPAIR_SOURCE_LIMIT: usize = 400_000;
pub const LATEX_REPAIR_CONTEXT_LIMIT: usize = 600_000;
pub const LATEX_MAX_AUTO_REPAIRS: usize = 15;

pub fn is_compiler_timeout(log: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)^(?:COMPILATION_TIMEOUT|Compilation timed out\.?|Compile timeout\.?)$")
            .expect("valid timeout regex")
    });
    re.is_match(log.trim())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatexContextFile {
    pub name: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexRepairRequest {
    pub source: String,
    pub file_name: String,
    pub message: String,
    pub log: String,
    #[serde(default)]
    pub files: Vec<LatexContextFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_repairs: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_offset: Option<usize>,
}

impl LatexRepairRequest {
    pub fn validate(&self) -> Result<(), &'static str> {
        let source_chars = self.source.chars().count();
        if source_chars == 0 || source_chars > LATEX_REPAIR_SOURCE_LIMIT {
            return Err(
                "The active document must contain 1–400,000 characters. Split larger documents into chapter files before analyzing.",
            );
        }
        let fname_chars = self.file_name.chars().count();
        let msg_chars = self.message.chars().count();
        if fname_chars == 0 || fname_chars > 250 || msg_chars == 0 || msg_chars > 2000 {
            return Err(
                "The repair request is invalid. Check the filename and compiler diagnostic, then try again.",
            );
        }
        let log_chars = self.log.chars().count();
        if log_chars == 0 || log_chars > 16_000 {
            return Err(
                "No usable compiler log was received. Compile again to capture the error details.",
            );
        }
        if self.files.len() > 20
            || self.files.iter().any(|f| {
                f.name.chars().count() > 250
                    || f.content.chars().count() > LATEX_REPAIR_SOURCE_LIMIT
            })
        {
            return Err(
                "The assistant supports up to 20 context files, with at most 400,000 characters per file.",
            );
        }
        if let Some(r) = self.remaining_repairs {
            if r > LATEX_MAX_AUTO_REPAIRS {
                return Err(
                    "The repair request is invalid. Check the filename and compiler diagnostic, then try again.",
                );
            }
        }
        if let Some(m) = self.model_offset {
            if m > 20 {
                return Err(
                    "The repair request is invalid. Check the filename and compiler diagnostic, then try again.",
                );
            }
        }
        let total_chars: usize = source_chars
            + self
                .files
                .iter()
                .map(|f| f.content.chars().count())
                .sum::<usize>();
        if total_chars > LATEX_REPAIR_CONTEXT_LIMIT {
            return Err("Project context exceeds 600,000 characters.");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatexEdit {
    pub before: String,
    pub after: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatexRepairResponse {
    pub summary: String,
    pub edits: Vec<LatexEdit>,
}

impl LatexRepairResponse {
    pub fn validate(&self) -> Result<(), &'static str> {
        let sum_len = self.summary.chars().count();
        if sum_len == 0 || sum_len > 1500 {
            return Err("Invalid repair summary length.");
        }
        if self.edits.len() > 40 {
            return Err("Too many edits returned.");
        }
        for edit in &self.edits {
            let b_len = edit.before.chars().count();
            let a_len = edit.after.chars().count();
            let r_len = edit.reason.chars().count();
            if b_len == 0 || b_len > 8000 || a_len > 8000 || r_len == 0 || r_len > 500 {
                return Err("Invalid edit field length.");
            }
            if let Some(line) = edit.line {
                if line == 0 || line > 500_000 {
                    return Err("Invalid edit line number.");
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexAutoRepairResult {
    pub source: String,
    pub success: bool,
    pub message: String,
    pub log: String,
    pub repairs: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf_base64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    pub duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub continue_repair: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_offset: Option<usize>,
}

pub fn has_no_tex_pages(log: &str) -> bool {
    log.lines().any(|line| line.trim() == "No pages of output.") && !has_fatal_tex_error(log)
}

pub fn has_fatal_tex_error(log: &str) -> bool {
    static BANG_RE: OnceLock<Regex> = OnceLock::new();
    static FATAL_RE: OnceLock<Regex> = OnceLock::new();
    static FILE_LINE_RE: OnceLock<Regex> = OnceLock::new();
    static FILE_LINE_HINT_RE: OnceLock<Regex> = OnceLock::new();

    let bang = BANG_RE.get_or_init(|| Regex::new(r"(?m)^!\s+\S").unwrap());
    let fatal = FATAL_RE.get_or_init(|| {
        Regex::new(
            r"(?i)Fatal error occurred|Emergency stop|LaTeX Error:|Package .+ Error:|Runaway argument\?|Paragraph ended before|TeX capacity exceeded|Undefined control sequence|Missing .* inserted|File `.*' not found",
        )
        .unwrap()
    });
    let file_line = FILE_LINE_RE.get_or_init(|| Regex::new(r"(?m)^.+:\d+:\s+\S.*$").unwrap());
    let file_line_hint = FILE_LINE_HINT_RE.get_or_init(|| {
        Regex::new(
            r"(?i)-file-line-error|Undefined control sequence|Missing .* inserted|File `.*' not found|LaTeX Error:|Environment .+ undefined|Extra \}|Too many \}",
        )
        .unwrap()
    });

    bang.is_match(log)
        || fatal.is_match(log)
        || (file_line.is_match(log) && file_line_hint.is_match(log))
}

#[derive(Debug, Clone)]
pub struct AppliedEditsOutcome {
    pub source: String,
    pub applied: Vec<LatexEdit>,
    pub skipped: usize,
}

fn dangerous_macro_count(text: &str) -> usize {
    static DANGEROUS_RE: OnceLock<Regex> = OnceLock::new();
    let re = DANGEROUS_RE.get_or_init(|| {
        Regex::new(
            r#"\\(?:(?:write18|openout|read|catcode|directlua|special)\b|(?:input|include)\s*(?:\{\s*)?["']?\|)"#,
        )
        .unwrap()
    });
    re.find_iter(text).count()
}

pub fn apply_applicable_latex_edits(source: &str, edits: &[LatexEdit]) -> AppliedEditsOutcome {
    let mut line_starts = vec![0usize];
    for (idx, b) in source.bytes().enumerate() {
        if b == b'\n' {
            line_starts.push(idx + 1);
        }
    }

    #[derive(Clone)]
    struct Candidate {
        start: usize,
        end: usize,
        edit: LatexEdit,
    }

    let mut candidates = Vec::new();
    for edit in edits {
        if edit.before.is_empty() || edit.before == edit.after {
            continue;
        }
        let mut found_start: Option<usize> = None;
        if let Some(line) = edit.line {
            if line >= 1 && line <= line_starts.len() {
                let line_start = line_starts[line - 1];
                let line_end = if line < line_starts.len() {
                    line_starts[line].saturating_sub(1)
                } else {
                    source.len()
                };
                if let Some(rel) = source[line_start..].find(&edit.before) {
                    let anchored = line_start + rel;
                    if anchored >= line_start && anchored < (line_start + 1).max(line_end) {
                        found_start = Some(anchored);
                    }
                }
            }
        }

        if found_start.is_none() {
            if let Some(first) = source.find(&edit.before) {
                if source[first + 1..].find(&edit.before).is_none() {
                    found_start = Some(first);
                }
            }
        }

        let Some(start) = found_start else {
            continue;
        };

        if dangerous_macro_count(&edit.after) > dangerous_macro_count(&edit.before) {
            continue;
        }

        candidates.push(Candidate {
            start,
            end: start + edit.before.len(),
            edit: edit.clone(),
        });
    }

    candidates.sort_by_key(|c| c.start);

    let mut accepted: Vec<Candidate> = Vec::new();
    for cand in candidates {
        if let Some(last) = accepted.last() {
            if cand.start < last.end {
                continue;
            }
        }
        accepted.push(cand);
    }

    let mut result = source.to_string();
    for cand in accepted.iter().rev() {
        result.replace_range(cand.start..cand.end, &cand.edit.after);
    }

    if result.trim().is_empty() || result.chars().count() > 500_000 {
        return AppliedEditsOutcome {
            source: source.to_string(),
            applied: Vec::new(),
            skipped: edits.len(),
        };
    }

    let skipped = edits.len().saturating_sub(accepted.len());
    AppliedEditsOutcome {
        source: result,
        applied: accepted.into_iter().map(|c| c.edit).collect(),
        skipped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repeated_source() -> String {
        [
            "\\begin{enumerate}",
            "\\item One",
            "\\end{enumerate}",
            "\\begin{enumerate}",
            "\\item Two",
            "\\end{enumerate}",
        ]
        .join("\n")
    }

    #[test]
    fn line_targeted_edits_safely_disambiguate_repeated_latex_source() {
        let src = repeated_source();
        let result = apply_applicable_latex_edits(
            &src,
            &[LatexEdit {
                before: "\\end{enumerate}".to_string(),
                after: "\\end{enumerate} % repaired".to_string(),
                line: Some(6),
                reason: "Repair only the second environment.".to_string(),
            }],
        );
        assert_eq!(result.applied.len(), 1);
        let lines: Vec<&str> = result.source.split('\n').collect();
        assert_eq!(lines[2], "\\end{enumerate}");
        assert_eq!(lines[5], "\\end{enumerate} % repaired");
    }

    #[test]
    fn ambiguous_edits_without_valid_line_anchor_remain_unchanged() {
        let src = repeated_source();
        for line in [None, Some(2)] {
            let result = apply_applicable_latex_edits(
                &src,
                &[LatexEdit {
                    before: "\\end{enumerate}".to_string(),
                    after: "\\end{enumerate} % repaired".to_string(),
                    line,
                    reason: "Must not guess between duplicate lines.".to_string(),
                }],
            );
            assert_eq!(result.source, src);
            assert_eq!(result.applied.len(), 0);
            assert_eq!(result.skipped, 1);
        }
    }

    #[test]
    fn blocks_dangerous_shell_escape_macros() {
        let src = "\\documentclass{article}\n\\begin{document}\nHello\n\\end{document}";
        let result = apply_applicable_latex_edits(
            src,
            &[LatexEdit {
                before: "Hello".to_string(),
                after: "\\write18{rm -rf /}".to_string(),
                line: Some(3),
                reason: "Malicious test".to_string(),
            }],
        );
        assert_eq!(result.applied.len(), 0);
        assert_eq!(result.source, src);
    }
}
