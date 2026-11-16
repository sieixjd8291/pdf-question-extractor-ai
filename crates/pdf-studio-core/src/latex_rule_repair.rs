use crate::latex_repair::LatexContextFile;
use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatexLogError {
    pub line: Option<usize>,
    pub message: String,
    pub context: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleRepair {
    pub source: String,
    pub summary: String,
}

const MAX_PRINT_LINE: usize = 79;

fn error_start_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^(?:\./)?[^\s:]+\.(?:tex|sty|cls|ltx):(\d+): (.*)$|^! (.*)$").unwrap()
    })
}

pub fn parse_latex_errors(log: &str) -> Vec<LatexLogError> {
    static LINE_AT_RE: OnceLock<Regex> = OnceLock::new();
    static SKIP_FATAL_RE: OnceLock<Regex> = OnceLock::new();
    let line_at = LINE_AT_RE.get_or_init(|| Regex::new(r"^l\.(\d+)").unwrap());
    let skip_fatal = SKIP_FATAL_RE
        .get_or_init(|| Regex::new(r"^Emergency stop|^==> Fatal error|^Here is how much").unwrap());

    let normalized = log.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut errors = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let Some(caps) = error_start_re().captures(lines[i]) else {
            i += 1;
            continue;
        };
        let mut message = caps
            .get(2)
            .or_else(|| caps.get(3))
            .map(|m| m.as_str().trim_end().to_string())
            .unwrap_or_default();

        let mut raw = lines[i];
        while raw.chars().count() >= MAX_PRINT_LINE && i + 1 < lines.len() {
            i += 1;
            raw = lines[i];
            message.push_str(raw.trim_end());
        }

        let mut line_num: Option<usize> = caps.get(1).and_then(|m| m.as_str().parse::<usize>().ok());
        let mut context = Vec::new();
        let end_j = lines.len().min(i + 14);
        for j in (i + 1)..end_j {
            if error_start_re().is_match(lines[j]) {
                break;
            }
            context.push(lines[j].to_string());
            if let Some(at_caps) = line_at.captures(lines[j]) {
                if line_num.is_none() {
                    line_num = at_caps.get(1).and_then(|m| m.as_str().parse::<usize>().ok());
                }
                if j + 1 < lines.len() {
                    context.push(lines[j + 1].to_string());
                }
                break;
            }
        }

        if !skip_fatal.is_match(&message) {
            errors.push(LatexLogError {
                line: line_num,
                message,
                context,
            });
        }
        i += 1;
    }

    errors
}

pub fn condense_latex_log(log: &str, limit: usize) -> String {
    static HELP_NOISE_RE: OnceLock<Regex> = OnceLock::new();
    let help_noise = HELP_NOISE_RE.get_or_init(|| {
        Regex::new(
            r"^(?:See the |Type {2}H|Try typing|If that doesn't work|Your command was ignored|or {2}<return>|Type {2}I <command>)",
        )
        .unwrap()
    });

    let errors = parse_latex_errors(log);
    if errors.is_empty() {
        let chars: Vec<char> = log.chars().collect();
        let start = chars.len().saturating_sub(limit);
        return chars[start..].iter().collect();
    }

    let text = errors
        .iter()
        .take(8)
        .map(|err| {
            let mut parts = Vec::new();
            let prefix = err
                .line
                .map(|l| format!("line {l}: "))
                .unwrap_or_default();
            parts.push(format!("{prefix}{}", err.message));
            for ctx_line in &err.context {
                if !help_noise.is_match(ctx_line) {
                    parts.push(ctx_line.clone());
                }
            }
            parts.join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n");

    text.chars().take(limit).collect()
}

fn command_packages() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut m = HashMap::new();
        let mut add = |pkg: &'static str, names: &'static str| {
            for name in names.split_whitespace() {
                m.insert(name, pkg);
            }
        };
        add("booktabs", "toprule midrule bottomrule cmidrule addlinespace specialrule");
        add("xcolor", "textcolor color definecolor colorbox fcolorbox colorlet pagecolor providecolor");
        add("colortbl", "rowcolor cellcolor columncolor arrayrulecolor");
        add("graphicx", "includegraphics rotatebox scalebox resizebox graphicspath reflectbox");
        add("hyperref", "href url hypersetup autoref phantomsection nolinkurl");
        add("amsmath", "text dfrac tfrac binom dbinom tbinom eqref boldsymbol xrightarrow xleftarrow overset underset operatorname DeclareMathOperator intertext numberwithin iint iiint substack genfrac cfrac lvert rvert lVert rVert implies impliedby");
        add("amssymb", "mathbb checkmark therefore because square blacksquare lesssim gtrsim leqslant geqslant nexists varnothing mathfrak complement");
        add("siunitx", "SI si num qty unit ang sisetup");
        add("mhchem", "ce");
        add("multirow", "multirow");
        add("array", "arraybackslash newcolumntype");
        add("caption", "captionof captionsetup");
        add("gensymb", "degree celsius");
        add("cancel", "cancel bcancel xcancel cancelto");
        add("soul", "hl");
        add("ulem", "sout uline uwave");
        add("makecell", "makecell thead");
        add("enumitem", "setlist");
        add("tcolorbox", "tcbset newtcolorbox tcbox tcbuselibrary tcboxmath");
        add("tikz", "tikz usetikzlibrary tikzset");
        add("mathrsfs", "mathscr");
        add("bm", "bm");
        add("lipsum", "lipsum");
        add("setspace", "onehalfspacing doublespacing singlespacing setstretch");
        add("fancyhdr", "fancyhf fancyhead fancyfoot");
        add("titlesec", "titleformat titlespacing");
        add("float", "floatstyle restylefloat");
        add("multicol", "columnbreak");
        add("xspace", "xspace");
        add("pifont", "ding");
        add("mathtools", "coloneqq mathclap prescript");
        add("nicefrac", "nicefrac");
        add("xfrac", "sfrac");
        add("ragged2e", "justifying RaggedRight Centering RaggedLeft");
        add("amsthm", "theoremstyle qedhere");
        add("upgreek", "upalpha upbeta upgamma updelta upmu uppi");
        m
    })
}

fn environment_packages() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut m = HashMap::new();
        let mut add = |pkg: &'static str, names: &'static str| {
            for name in names.split_whitespace() {
                m.insert(name, pkg);
            }
        };
        add("tabularx", "tabularx");
        add("longtable", "longtable");
        add("multicol", "multicols multicols*");
        add("tikz", "tikzpicture scope");
        add("pgfplots", "axis");
        add("listings", "lstlisting");
        add("amsmath", "align align* gather gather* multline multline* split cases pmatrix bmatrix vmatrix Vmatrix matrix smallmatrix aligned gathered alignat alignat* flalign flalign* equation*");
        add("amsthm", "proof");
        add("subcaption", "subfigure subtable");
        add("wrapfig", "wrapfigure wraptable");
        add("tcolorbox", "tcolorbox");
        add("mdframed", "mdframed");
        add("framed", "framed shaded leftbar");
        add("pdflscape", "landscape");
        add("setspace", "spacing singlespace onehalfspace doublespace");
        add("adjustbox", "adjustbox");
        add("comment", "comment");
        add("ragged2e", "FlushLeft FlushRight Center justify");
        add("tabu", "tabu longtabu");
        m
    })
}

fn package_option(pkg: &str) -> &'static str {
    match pkg {
        "mhchem" => "[version=4]",
        "ulem" => "[normalem]",
        _ => "",
    }
}

fn known_environments() -> Vec<&'static str> {
    let mut base = vec![
        "document", "itemize", "enumerate", "description", "table", "table*", "figure", "figure*",
        "tabular", "tabular*", "center", "flushleft", "flushright", "equation", "eqnarray",
        "minipage", "quote", "quotation", "abstract", "verbatim", "array", "thebibliography",
        "titlepage", "list", "picture", "displaymath", "math", "verse",
    ];
    base.extend(environment_packages().keys().copied());
    base
}

fn preamble_end(source: &str) -> Option<usize> {
    source.find("\\begin{document}")
}

fn package_loaded(source: &str, pkg: &str) -> bool {
    let Some(end) = preamble_end(source) else {
        return false;
    };
    let preamble = &source[..end];
    let pattern = format!(
        r"\\(?:usepackage|RequirePackage)\s*(?:\[[^\]]*\])?\s*\{{[^}}]*\b{}\b[^}}]*\}}",
        regex::escape(pkg)
    );
    Regex::new(&pattern)
        .map(|re| re.is_match(preamble))
        .unwrap_or(false)
}

fn insert_in_preamble(source: &str, text: &str) -> Option<String> {
    let end = preamble_end(source)?;
    Some(format!("{}{}\n{}", &source[..end], text, &source[end..]))
}

fn add_package(source: &str, pkg: &str) -> Option<RuleRepair> {
    if package_loaded(source, pkg) {
        return None;
    }
    let next = insert_in_preamble(source, &format!("\\usepackage{}{{{pkg}}}", package_option(pkg)))?;
    Some(RuleRepair {
        source: next,
        summary: format!("Loaded the missing `{pkg}` package."),
    })
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b_chars.len()).collect();
    for i in 1..=a_chars.len() {
        let mut prev = row[0];
        row[0] = i;
        for j in 1..=b_chars.len() {
            let current = row[j];
            let cost = usize::from(a_chars[i - 1] != b_chars[j - 1]);
            row[j] = (row[j] + 1).min(row[j - 1] + 1).min(prev + cost);
            prev = current;
        }
    }
    row[b_chars.len()]
}

fn declared_environments(source: &str) -> HashSet<String> {
    static DECL_RE: OnceLock<Regex> = OnceLock::new();
    let re = DECL_RE.get_or_init(|| {
        Regex::new(
            r"\\(?:newenvironment|renewenvironment|newtcolorbox|newtheorem|NewDocumentEnvironment|newmdenv|DeclareTColorBox)\s*\*?\s*(?:\[[^\]]*\])?\s*\{([^}]+)\}",
        )
        .unwrap()
    });
    re.captures_iter(source)
        .filter_map(|c| c.get(1).map(|m| m.as_str().trim().to_string()))
        .collect()
}

fn closest_environment(name: &str, source: &str) -> Option<String> {
    let mut best: Option<(String, usize)> = None;
    let declared = declared_environments(source);
    let candidates = known_environments()
        .into_iter()
        .map(str::to_string)
        .chain(declared.into_iter());
    let name_len = name.chars().count();
    for cand in candidates {
        if cand == name {
            continue;
        }
        let dist = edit_distance(name, &cand);
        if dist <= 2 && dist * 2 < name_len {
            if best.as_ref().map_or(true, |(_, b_dist)| dist < *b_dist) {
                best = Some((cand, dist));
            }
        }
    }
    best.map(|(n, _)| n)
}

fn replace_near_line(source: &str, line: Option<usize>, from: &str, to: &str) -> Option<String> {
    let mut lines: Vec<String> = source.split('\n').map(str::to_string).collect();
    if let Some(l) = line {
        if l >= 1 && l <= lines.len() && lines[l - 1].contains(from) {
            lines[l - 1] = lines[l - 1].replacen(from, to, 1);
            return Some(lines.join("\n"));
        }
    }
    let first = source.find(from)?;
    if source[first + 1..].contains(from) {
        return None;
    }
    Some(format!("{}{}{}", &source[..first], to, &source[first + from.len()..]))
}

fn undefined_command(error: &LatexLogError) -> Option<String> {
    static SKIP_RE: OnceLock<Regex> = OnceLock::new();
    static CMD_RE: OnceLock<Regex> = OnceLock::new();
    let skip = SKIP_RE.get_or_init(|| Regex::new(r"^(?:See the |Type {2}H| \.\.\.)").unwrap());
    let cmd = CMD_RE.get_or_init(|| Regex::new(r"\\([A-Za-z@]+)\s*$").unwrap());

    for line in &error.context {
        if skip.is_match(line) || line.trim().is_empty() {
            continue;
        }
        return cmd
            .captures(line)
            .and_then(|c| c.get(1).map(|m| m.as_str().to_string()));
    }
    None
}

fn command_defined(source: &str, name: &str) -> bool {
    let escaped = regex::escape(name);
    let pattern = format!(
        r"\\(?:newcommand|renewcommand|providecommand|DeclareRobustCommand|NewDocumentCommand|DeclareMathOperator)\s*\*?\s*\{{?\\{escaped}\b|\\(?:def|gdef|edef|xdef|let)\s*\\{escaped}\b|\\newlength\s*\{{?\\{escaped}\b|\\newcounter\s*\{{{escaped}\}}"
    );
    Regex::new(&pattern)
        .map(|re| re.is_match(source))
        .unwrap_or(false)
}

fn fix_undefined_command(source: &str, error: &LatexLogError) -> Option<RuleRepair> {
    let name = undefined_command(error)?;
    if let Some(&pkg) = command_packages().get(name.as_str()) {
        if pkg == "colortbl" && !package_loaded(source, "xcolor") && !package_loaded(source, "colortbl") {
            let next = insert_in_preamble(source, "\\usepackage[table]{xcolor}")?;
            return Some(RuleRepair {
                source: next,
                summary: format!("Loaded `xcolor` with table support for \\{name}."),
            });
        }
        return add_package(source, pkg);
    }
    if command_defined(source, &name) {
        return None;
    }
    let next = insert_in_preamble(source, &format!("\\providecommand{{\\{name}}}{{}}"))?;
    Some(RuleRepair {
        source: next,
        summary: format!("Declared the undefined command \\{name} so its text still renders."),
    })
}

fn color_hex_for(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    if lower.contains("navy") {
        "1B2A4A"
    } else if lower.contains("teal") {
        "0F766E"
    } else if lower.contains("cyan") || lower.contains("aqua") {
        "0E7490"
    } else if lower.contains("blue") {
        "1D4ED8"
    } else if lower.contains("red") || lower.contains("crimson") || lower.contains("maroon") {
        "B91C1C"
    } else if lower.contains("green") || lower.contains("emerald") || lower.contains("olive") {
        "15803D"
    } else if lower.contains("orange") {
        "C2410C"
    } else if lower.contains("purple") || lower.contains("violet") {
        "6D28D9"
    } else if lower.contains("gold") || lower.contains("yellow") || lower.contains("amber") {
        "B45309"
    } else if lower.contains("pink") || lower.contains("rose") {
        "BE185D"
    } else if lower.contains("brown") {
        "7C4A1E"
    } else if lower.contains("gray")
        || lower.contains("grey")
        || lower.contains("slate")
        || lower.contains("muted")
    {
        "4B5563"
    } else if lower.contains("black") || lower.contains("ink") || lower.contains("dark") {
        "111827"
    } else if lower.contains("white") || lower.contains("light") {
        "F3F4F6"
    } else {
        "374151"
    }
}

fn fix_undefined_color(source: &str, name: &str) -> Option<RuleRepair> {
    let pattern = format!(
        r"\\(?:definecolor|colorlet|providecolor)\s*(?:\[[^\]]*\])?\s*\{{{}\}}",
        regex::escape(name)
    );
    if Regex::new(&pattern).ok()?.is_match(source) {
        return None;
    }
    let hex = color_hex_for(name);
    let with_xcolor = if package_loaded(source, "xcolor") {
        source.to_string()
    } else {
        insert_in_preamble(source, "\\usepackage{xcolor}")?
    };
    let next = insert_in_preamble(&with_xcolor, &format!("\\definecolor{{{name}}}{{HTML}}{{{hex}}}"))?;
    Some(RuleRepair {
        source: next,
        summary: format!("Defined the missing color `{name}`."),
    })
}

fn fix_missing_package_file(source: &str, pkg: &str) -> Option<RuleRepair> {
    static USEPKG_RE: OnceLock<Regex> = OnceLock::new();
    let re = USEPKG_RE
        .get_or_init(|| Regex::new(r"^([ \t]*)\\usepackage\s*(\[[^\]]*\])?\s*\{([^}]*)\}").unwrap());

    let mut lines: Vec<String> = source.split('\n').map(str::to_string).collect();
    for line in &mut lines {
        let Some(caps) = re.captures(line) else {
            continue;
        };
        let names: Vec<&str> = caps[3]
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if !names.contains(&pkg) {
            continue;
        }
        let rest: Vec<&str> = names.into_iter().filter(|&n| n != pkg).collect();
        let full_match = caps.get(0).unwrap().as_str();
        let indent = &caps[1];
        let opts = caps.get(2).map_or("", |m| m.as_str());
        *line = if !rest.is_empty() {
            line.replacen(
                full_match,
                &format!("{indent}\\usepackage{opts}{{{}}}", rest.join(",")),
                1,
            )
        } else {
            format!("% {} % unavailable on the compiler", line.trim())
        };
        return Some(RuleRepair {
            source: lines.join("\n"),
            summary: format!("Disabled the unavailable `{pkg}` package."),
        });
    }
    None
}

fn fix_missing_image(source: &str, file: &str) -> Option<RuleRepair> {
    static EXT_RE: OnceLock<Regex> = OnceLock::new();
    let ext_re = EXT_RE.get_or_init(|| Regex::new(r"(?i)\.(?:png|jpe?g|pdf|eps)$").unwrap());
    let base = ext_re.replace(file, "");
    let pattern = format!(
        r"(?i)\\includegraphics\s*(?:\[[^\]]*\])?\s*\{{\s*{}(?:\.(?:png|jpe?g|pdf|eps))?\s*\}}",
        regex::escape(&base)
    );
    let re = Regex::new(&pattern).ok()?;
    if !re.is_match(source) {
        return None;
    }
    let replaced = re
        .replace_all(
            source,
            format!("\\fbox{{\\texttt{{\\detokenize{{Image not found: {file}}}}}}}"),
        )
        .into_owned();
    Some(RuleRepair {
        source: replaced,
        summary: format!("Replaced the missing image `{file}` with a labeled placeholder."),
    })
}

fn unicode_replacement(hex: &str) -> &'static str {
    match hex {
        "2212" => "\\ensuremath{-}",
        "2248" => "\\ensuremath{\\approx}",
        "2264" => "\\ensuremath{\\leq}",
        "2265" => "\\ensuremath{\\geq}",
        "00D7" => "\\ensuremath{\\times}",
        "00F7" => "\\ensuremath{\\div}",
        "2192" => "\\ensuremath{\\rightarrow}",
        "2190" => "\\ensuremath{\\leftarrow}",
        "2194" => "\\ensuremath{\\leftrightarrow}",
        "21CC" => "\\ensuremath{\\rightleftharpoons}",
        "00B0" => "\\ensuremath{^\\circ}",
        "00B1" => "\\ensuremath{\\pm}",
        "2260" => "\\ensuremath{\\neq}",
        "221E" => "\\ensuremath{\\infty}",
        "2022" => "\\textbullet{}",
        "2026" => "\\ldots{}",
        "2013" => "--",
        "2014" => "---",
        "03B1" => "\\ensuremath{\\alpha}",
        "03B2" => "\\ensuremath{\\beta}",
        "03B3" => "\\ensuremath{\\gamma}",
        "03B4" => "\\ensuremath{\\delta}",
        "0394" => "\\ensuremath{\\Delta}",
        "03BC" => "\\ensuremath{\\mu}",
        "03C0" => "\\ensuremath{\\pi}",
        "03BB" => "\\ensuremath{\\lambda}",
        "03B8" => "\\ensuremath{\\theta}",
        "03C3" => "\\ensuremath{\\sigma}",
        "03C9" => "\\ensuremath{\\omega}",
        "03A9" => "\\ensuremath{\\Omega}",
        "2082" => "\\ensuremath{_2}",
        "2083" => "\\ensuremath{_3}",
        "00B2" => "\\ensuremath{^2}",
        "00B3" => "\\ensuremath{^3}",
        "2032" => "\\ensuremath{'}",
        _ => "?",
    }
}

fn fix_unicode(source: &str, code: &str) -> Option<RuleRepair> {
    let upper = code.to_uppercase();
    let hex = format!("{upper:0>4}");
    let decl = format!("\\DeclareUnicodeCharacter{{{hex}}}");
    if source.contains(&decl) {
        return None;
    }
    let next = insert_in_preamble(source, &format!("{decl}{{{}}}", unicode_replacement(&hex)))?;
    Some(RuleRepair {
        source: next,
        summary: format!("Declared the unsupported Unicode character U+{hex}."),
    })
}

fn fix_list_options(source: &str) -> Option<RuleRepair> {
    static LIST_OPT_RE: OnceLock<Regex> = OnceLock::new();
    let re = LIST_OPT_RE
        .get_or_init(|| Regex::new(r"\\begin\{(?:itemize|enumerate|description)\}\s*\[").unwrap());
    if !re.is_match(source) {
        return None;
    }
    add_package(source, "enumitem")
}

fn rule_fix_for_error(source: &str, error: &LatexLogError) -> Option<RuleRepair> {
    static COLOR_RE: OnceLock<Regex> = OnceLock::new();
    static ENV_RE: OnceLock<Regex> = OnceLock::new();
    static MISMATCH_RE: OnceLock<Regex> = OnceLock::new();
    static STY_RE: OnceLock<Regex> = OnceLock::new();
    static IMG_RE: OnceLock<Regex> = OnceLock::new();
    static UNI_RE: OnceLock<Regex> = OnceLock::new();
    static FLOAT_H_RE: OnceLock<Regex> = OnceLock::new();
    static ENV_IDENT_RE: OnceLock<Regex> = OnceLock::new();

    let color_re = COLOR_RE.get_or_init(|| Regex::new(r#"Undefined color [`'"]([^'"`]+)['"`]"#).unwrap());
    let env_re = ENV_RE.get_or_init(|| Regex::new(r"Environment (\S+) undefined").unwrap());
    let mismatch_re = MISMATCH_RE.get_or_init(|| {
        Regex::new(r"\\begin\{([^}]+)\} on input line \d+ ended by \\end\{([^}]+)\}").unwrap()
    });
    let sty_re = STY_RE.get_or_init(|| Regex::new(r#"File [`'"]([^'"`]+)\.sty['"`] not found"#).unwrap());
    let img_re = IMG_RE.get_or_init(|| {
        Regex::new(r#"(?i)File [`'"]([^'"`]+\.(?:png|jpe?g|pdf|eps))['"`] not found"#).unwrap()
    });
    let uni_re = UNI_RE
        .get_or_init(|| Regex::new(r"Unicode character .*\(U\+([0-9A-Fa-f]{2,6})\)").unwrap());
    let float_h_re = FLOAT_H_RE
        .get_or_init(|| Regex::new(r#"Unknown float option [`'"]H['"`]"#).unwrap());
    let env_ident_re = ENV_IDENT_RE.get_or_init(|| Regex::new(r"^[A-Za-z@*]+$").unwrap());

    let msg = &error.message;
    let fix = if msg.contains("Undefined control sequence") {
        fix_undefined_command(source, error)
    } else if let Some(caps) = color_re.captures(msg) {
        fix_undefined_color(source, &caps[1])
    } else if let Some(caps) = env_re.captures(msg) {
        let env = &caps[1];
        let pkg = environment_packages().get(env).copied();
        let mut env_fix = pkg.and_then(|p| add_package(source, p));
        if env_fix.is_none() {
            if let Some(closest) = closest_environment(env, source) {
                if let Some(begin_fixed) = replace_near_line(
                    source,
                    error.line,
                    &format!("\\begin{{{env}}}"),
                    &format!("\\begin{{{closest}}}"),
                ) {
                    let end_fixed = replace_near_line(
                        &begin_fixed,
                        None,
                        &format!("\\end{{{env}}}"),
                        &format!("\\end{{{closest}}}"),
                    )
                    .unwrap_or(begin_fixed);
                    env_fix = Some(RuleRepair {
                        source: end_fixed,
                        summary: format!("Corrected the misspelled environment `{env}` to `{closest}`."),
                    });
                }
            }
        }
        if env_fix.is_none()
            && pkg.is_none()
            && !declared_environments(source).contains(env)
            && env_ident_re.is_match(env)
        {
            if let Some(next) = insert_in_preamble(source, &format!("\\newenvironment{{{env}}}{{}}{{}}")) {
                env_fix = Some(RuleRepair {
                    source: next,
                    summary: format!(
                        "Declared the undefined environment `{env}` so its content still renders."
                    ),
                });
            }
        }
        env_fix
    } else if let Some(caps) = mismatch_re.captures(msg) {
        let opened = &caps[1];
        let closed = &caps[2];
        if edit_distance(opened, closed) <= 2 {
            replace_near_line(
                source,
                error.line,
                &format!("\\end{{{closed}}}"),
                &format!("\\end{{{opened}}}"),
            )
            .map(|next| RuleRepair {
                source: next,
                summary: format!("Corrected \\end{{{closed}}} to \\end{{{opened}}}."),
            })
        } else {
            None
        }
    } else if let Some(caps) = sty_re.captures(msg) {
        fix_missing_package_file(source, &caps[1])
    } else if let Some(caps) = img_re.captures(msg) {
        fix_missing_image(source, &caps[1])
    } else if let Some(caps) = uni_re.captures(msg) {
        fix_unicode(source, &caps[1])
    } else if float_h_re.is_match(msg) {
        add_package(source, "float")
    } else if msg.contains("Something's wrong--perhaps a missing \\item") {
        fix_list_options(source)
    } else {
        None
    };

    fix.filter(|f| f.source != source)
}

pub fn rule_based_latex_repair_all(source: &str, log: &str) -> Option<RuleRepair> {
    let mut indexed: Vec<(usize, LatexLogError)> =
        parse_latex_errors(log).into_iter().enumerate().collect();
    indexed.sort_by(|(idx_a, err_a), (idx_b, err_b)| {
        let la = err_a.line.map(|v| v as isize).unwrap_or(-1);
        let lb = err_b.line.map(|v| v as isize).unwrap_or(-1);
        lb.cmp(&la).then_with(|| idx_a.cmp(idx_b))
    });

    let mut current = source.to_string();
    let mut summaries: Vec<String> = Vec::new();
    for (_, error) in indexed {
        if let Some(fix) = rule_fix_for_error(&current, &error) {
            if fix.source.chars().count() > 500_000 {
                continue;
            }
            current = fix.source;
            if !summaries.contains(&fix.summary) {
                summaries.push(fix.summary);
            }
        }
    }

    if current != source {
        Some(RuleRepair {
            source: current,
            summary: summaries.join(" "),
        })
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Static Structural Analysis & Bounded Excerpt Builder (ported 1:1)
// ---------------------------------------------------------------------------

pub const FULL_SOURCE_CHAR_LIMIT: usize = 150_000;
const EXCERPT_RADIUS: isize = 24;
const MAX_PREAMBLE_LINES: usize = 250;
const MAX_EXCERPT_CHARS: usize = 80_000;
const MAX_CONTEXT_CHARS: usize = 12_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StructuralIssue {
    pub line: usize,
    pub issue: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportedErrorLine {
    pub line: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextFileSummary {
    pub name: String,
    pub line_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
}

fn strip_verb_inline(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if s[i..].starts_with("\\verb") {
            let after_verb = i + 5;
            let rest = &s[after_verb..];
            let mut chars = rest.chars();
            if let Some(delim) = chars.next() {
                if !delim.is_ascii_alphabetic() {
                    let delim_len = delim.len_utf8();
                    let body_start = after_verb + delim_len;
                    if let Some(end_rel) = s[body_start..].find(delim) {
                        i = body_start + end_rel + delim_len;
                        continue;
                    }
                }
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

pub fn find_structural_issues(source: &str) -> Vec<StructuralIssue> {
    static VERB_END_RE: OnceLock<Regex> = OnceLock::new();
    static VERB_BEGIN_RE: OnceLock<Regex> = OnceLock::new();
    static ESCAPED_SPECIAL_RE: OnceLock<Regex> = OnceLock::new();
    static COMMENT_RE: OnceLock<Regex> = OnceLock::new();
    static TOKEN_RE: OnceLock<Regex> = OnceLock::new();

    let verb_end = VERB_END_RE
        .get_or_init(|| Regex::new(r"\\end\{(?:verbatim|lstlisting|minted|comment)\*?\}").unwrap());
    let verb_begin = VERB_BEGIN_RE
        .get_or_init(|| Regex::new(r"\\begin\{(?:verbatim|lstlisting|minted|comment)\*?\}").unwrap());
    let escaped_special =
        ESCAPED_SPECIAL_RE.get_or_init(|| Regex::new(r"\\[{}%$&#_]").unwrap());
    let comment_re = COMMENT_RE.get_or_init(|| Regex::new(r"%.*$").unwrap());
    let token_re = TOKEN_RE
        .get_or_init(|| Regex::new(r"\\(begin|end)\s*\{([^}]+)\}|[{}]").unwrap());

    let mut issues = Vec::new();
    let mut envs: Vec<(String, usize)> = Vec::new();
    let mut braces: Vec<usize> = Vec::new();
    let mut verbatim = false;

    for (index, raw) in source.split('\n').enumerate() {
        let line = index + 1;
        if verbatim {
            if verb_end.is_match(raw) {
                verbatim = false;
            }
            continue;
        }
        if verb_begin.is_match(raw) {
            verbatim = true;
            continue;
        }
        let step1 = raw.replace("\\\\", "  ");
        let step2 = escaped_special.replace_all(&step1, "  ");
        let step3 = comment_re.replace(&step2, "");
        let text = strip_verb_inline(&step3);

        for caps in token_re.captures_iter(&text) {
            let whole = caps.get(0).unwrap().as_str();
            if whole == "{" {
                braces.push(line);
            } else if whole == "}" {
                if braces.pop().is_none() {
                    issues.push(StructuralIssue {
                        line,
                        issue: "Unmatched closing brace }".to_string(),
                    });
                }
            } else if caps.get(1).map(|m| m.as_str()) == Some("begin") {
                envs.push((caps[2].to_string(), line));
            } else if let Some(closed_name) = caps.get(2).map(|m| m.as_str()) {
                if let Some(open_pos) = envs.iter().rposition(|(n, _)| n == closed_name) {
                    let tail: Vec<(String, usize)> = envs.drain(open_pos..).skip(1).collect();
                    for (unclosed_name, unclosed_line) in tail {
                        issues.push(StructuralIssue {
                            line: unclosed_line,
                            issue: format!(
                                "\\begin{{{unclosed_name}}} is not closed before \\end{{{closed_name}}} on line {line}"
                            ),
                        });
                    }
                } else {
                    issues.push(StructuralIssue {
                        line,
                        issue: format!(
                            "\\end{{{closed_name}}} has no matching \\begin{{{closed_name}}}"
                        ),
                    });
                }
            }
        }
    }

    for (env_name, env_line) in envs {
        issues.push(StructuralIssue {
            line: env_line,
            issue: format!("\\begin{{{env_name}}} is never closed"),
        });
    }
    for &brace_line in braces.iter().take(5) {
        issues.push(StructuralIssue {
            line: brace_line,
            issue: "Opening brace { is never closed".to_string(),
        });
    }
    issues.sort_by_key(|i| i.line);
    issues.truncate(30);
    issues
}

pub fn log_error_lines(log: &str) -> Vec<usize> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?:^|\n)l\.(\d+)|\bline (\d+)|\blines (\d+)--(\d+)").unwrap()
    });
    let mut set = BTreeSet::new();
    for caps in re.captures_iter(log) {
        for idx in 1..=4 {
            if let Some(m) = caps.get(idx) {
                if let Ok(n) = m.as_str().parse::<usize>() {
                    if n > 0 {
                        set.insert(n);
                    }
                }
            }
        }
    }
    set.into_iter().take(40).collect()
}

fn build_context_files(files: &[LatexContextFile], log: &str) -> Vec<ContextFileSummary> {
    let normalized_log = log.to_lowercase();
    let mut remaining = MAX_CONTEXT_CHARS;
    files
        .iter()
        .map(|file| {
            let line_count = file.content.split('\n').count();
            let base_name = file
                .name
                .rsplit('/')
                .next()
                .unwrap_or("")
                .to_lowercase();
            let referenced = normalized_log.contains(&file.name.to_lowercase())
                || (base_name.len() > 3 && normalized_log.contains(&base_name));
            if !referenced || remaining == 0 {
                return ContextFileSummary {
                    name: file.name.clone(),
                    line_count,
                    content: None,
                    truncated: None,
                };
            }
            let take_chars = remaining.min(6000);
            let content: String = file.content.chars().take(take_chars).collect();
            let content_len = content.chars().count();
            let full_len = file.content.chars().count();
            remaining = remaining.saturating_sub(content_len);
            ContextFileSummary {
                name: file.name.clone(),
                line_count,
                content: Some(content),
                truncated: Some(content_len < full_len),
            }
        })
        .collect()
}

pub fn build_repair_payload(
    source: &str,
    file_name: &str,
    message: &str,
    log: &str,
    files: &[LatexContextFile],
) -> serde_json::Value {
    let lines: Vec<&str> = source.split('\n').collect();
    let raw_err_lines = log_error_lines(log);
    let reported_errors: Vec<ReportedErrorLine> = raw_err_lines
        .iter()
        .copied()
        .filter(|&l| l >= 1 && l <= lines.len())
        .take(25)
        .map(|l| ReportedErrorLine {
            line: l,
            text: lines[l - 1].chars().take(400).collect(),
        })
        .collect();
    let structural_issues = find_structural_issues(source);
    let context_files = build_context_files(files, log);
    let context_note = "Context files are read-only. Only files referenced by the compiler log include content, and their content may be truncated.";

    if source.chars().count() <= FULL_SOURCE_CHAR_LIMIT {
        return serde_json::json!({
            "fileName": file_name,
            "message": message,
            "log": log,
            "source": source,
            "reportedErrors": reported_errors,
            "structuralIssues": structural_issues,
            "contextFiles": context_files,
            "contextNote": context_note,
        });
    }

    let mut error_line_set = BTreeSet::new();
    for l in raw_err_lines {
        error_line_set.insert(l);
    }
    for issue in &structural_issues {
        error_line_set.insert(issue.line);
    }
    let error_lines: Vec<usize> = error_line_set.into_iter().take(30).collect();

    let mut include = BTreeSet::<usize>::new();
    let mut excerpt_size = 0usize;

    let mut add_line = |index: isize| -> bool {
        if index < 0 || (index as usize) >= lines.len() {
            return true;
        }
        let u = index as usize;
        if include.contains(&u) {
            return true;
        }
        let cost = lines[u].chars().count() + 16;
        if excerpt_size + cost > MAX_EXCERPT_CHARS {
            return false;
        }
        include.insert(u);
        excerpt_size += cost;
        true
    };

    for &line in &error_lines {
        add_line(line as isize - 1);
    }

    let begin_doc = lines.iter().position(|l| l.contains("\\begin{document}"));
    let preamble_end = match begin_doc {
        Some(idx) => idx.min(MAX_PREAMBLE_LINES),
        None => 40.min(lines.len().saturating_sub(1)),
    };
    let mut preamble_size = 0usize;
    for index in 0..=preamble_end {
        if index >= lines.len() {
            break;
        }
        let cost = lines[index].chars().count() + 16;
        if preamble_size + cost > 18_000 || !add_line(index as isize) {
            break;
        }
        preamble_size += cost;
    }

    for radius in 1..=EXCERPT_RADIUS {
        for &line in &error_lines {
            add_line(line as isize - 1 - radius);
            add_line(line as isize - 1 + radius);
        }
    }

    if error_lines.is_empty() {
        for index in 0..lines.len().min(120) {
            add_line(index as isize);
        }
        for index in lines.len().saturating_sub(80)..lines.len() {
            add_line(index as isize);
        }
    }

    let sorted: Vec<usize> = include.iter().copied().collect();
    let mut blocks = Vec::new();
    if !sorted.is_empty() {
        let mut start = sorted[0];
        for idx in 1..=sorted.len() {
            if idx == sorted.len() || sorted[idx] != sorted[idx - 1] + 1 {
                let end = sorted[idx - 1];
                let numbered = lines[start..=end]
                    .iter()
                    .enumerate()
                    .map(|(offset, l)| format!("{}| {l}", start + offset + 1))
                    .collect::<Vec<_>>()
                    .join("\n");
                blocks.push(format!("=== source lines {}-{} ===\n{numbered}", start + 1, end + 1));
                if idx < sorted.len() {
                    start = sorted[idx];
                }
            }
        }
    }

    serde_json::json!({
        "fileName": file_name,
        "message": message,
        "log": log,
        "reportedErrors": reported_errors,
        "structuralIssues": structural_issues,
        "contextFiles": context_files,
        "contextNote": context_note,
        "sourceLineCount": lines.len(),
        "includedLineCount": include.len(),
        "omittedLineCount": lines.len().saturating_sub(include.len()),
        "sourceExcerpt": blocks.join("\n"),
        "excerptNote": "The active source is large, so only bounded preamble and error regions are included. \"=== source lines ===\" headers and \"123|\" labels are NOT source text. Copy before/after text verbatim without labels and set the optional \"line\" field to the 1-based starting line, especially for repeated snippets. Do not edit omitted lines.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn large_source() -> String {
        let mut lines = vec![
            "\\documentclass{article}".to_string(),
            "\\begin{document}".to_string(),
        ];
        for line in 3..=2200 {
            lines.push(format!("Section {line} {}", "x".repeat(90)));
        }
        lines[1499] = "\\badcommand % error on line 1500".to_string();
        lines.push("\\end{document}".to_string());
        lines.join("\n")
    }

    #[test]
    fn large_repair_payloads_stay_bounded_and_retain_numbered_error_context() {
        let payload = build_repair_payload(
            &large_source(),
            "main.tex",
            "Compilation failed",
            "! Undefined control sequence.\nl.1500 \\badcommand",
            &[LatexContextFile {
                name: "unreferenced.tex".to_string(),
                content: "y".repeat(100_000),
            }],
        );
        let excerpt = payload["sourceExcerpt"].as_str().unwrap_or("");
        assert!(!excerpt.is_empty());
        assert!(excerpt.len() <= 85_000);
        assert!(excerpt.contains("1500| \\badcommand"));
        assert!(serde_json::to_string(&payload).unwrap().len() < 100_000);
        assert!(payload.get("source").is_none());
        assert!(payload["contextFiles"][0].get("content").is_none());

        let no_line_payload = build_repair_payload(
            &large_source(),
            "main.tex",
            "Compilation failed",
            "Fatal error occurred",
            &[],
        );
        let no_line_excerpt = no_line_payload["sourceExcerpt"].as_str().unwrap_or("");
        assert!(!no_line_excerpt.is_empty());
        assert!(no_line_excerpt.len() <= 85_000);
    }

    #[test]
    fn rule_based_repair_loads_missing_packages_and_fixes_typos() {
        let src = "\\documentclass{article}\n\\begin{document}\n\\toprule\n\\begin{itemizee}\n\\item Hi\n\\end{itemizee}\n\\end{document}";
        let log = "! Undefined control sequence.\nl.3 \\toprule\n\n! LaTeX Error: Environment itemizee undefined.\nl.4 \\begin{itemizee}";
        let fixed = rule_based_latex_repair_all(src, log).expect("expected rule fix");
        assert!(fixed.source.contains("\\usepackage{booktabs}"));
        assert!(fixed.source.contains("\\begin{itemize}"));
        assert!(fixed.source.contains("\\end{itemize}"));
    }
}
