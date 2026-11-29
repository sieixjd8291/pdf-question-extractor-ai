use pdf_studio_core::latex_repair::{has_fatal_tex_error, has_no_tex_pages, is_compiler_timeout, LatexContextFile};
use regex::Regex;
use reqwest::Client;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::process::Command;

const ENGINES: &[&str] = &["tectonic", "xelatex", "pdflatex", "lualatex"];
const VERSION_TIMEOUT: Duration = Duration::from_secs(4);
const COMPILE_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_TEX_BYTES: usize = 4 * 1024 * 1024;
const REMOTE_COMPILER_URL: &str = "https://latex.ytotech.com/builds/sync";
const FALLBACK_REMOTE_COMPILER_URL: &str = "https://texlive.net/cgi-bin/latexcgi";
const REMOTE_CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const PRIMARY_REMOTE_TIMEOUT: Duration = Duration::from_secs(35);
const FALLBACK_REMOTE_TIMEOUT: Duration = Duration::from_secs(45);
const UPSTREAM_COOLDOWN: Duration = Duration::from_secs(60);
const SUCCESS_CACHE_TTL: Duration = Duration::from_secs(600);
const SUCCESS_CACHE_MAX: usize = 24;

fn ytotech_cooldown() -> &'static Mutex<Option<Instant>> {
    static UNTIL: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    UNTIL.get_or_init(|| Mutex::new(None))
}

fn is_ytotech_cooling_down() -> bool {
    ytotech_cooldown()
        .lock()
        .ok()
        .and_then(|g| *g)
        .map(|until| Instant::now() < until)
        .unwrap_or(false)
}

fn mark_ytotech_unhealthy() {
    if let Ok(mut guard) = ytotech_cooldown().lock() {
        *guard = Some(Instant::now() + UPSTREAM_COOLDOWN);
    }
}

fn clear_ytotech_cooldown() {
    if let Ok(mut guard) = ytotech_cooldown().lock() {
        *guard = None;
    }
}

#[derive(Debug, Clone)]
pub struct CompileOutcome {
    pub status_code: u16,
    pub json: Option<Value>,
    pub pdf: Option<Vec<u8>>,
    pub engine: Option<String>,
    pub via: Option<&'static str>,
}

fn tail_log(text: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

fn declared_engine(tex: &str) -> Option<&'static str> {
    static MAGIC_RE: OnceLock<Regex> = OnceLock::new();
    let magic = MAGIC_RE.get_or_init(|| Regex::new(r"(?im)^\s*%\s*!\s*TEX\s+(?:TS-)?program\s*=\s*(\w+)").unwrap());
    match magic.captures(tex)?[1].to_ascii_lowercase().as_str() {
        "xelatex" => Some("xelatex"),
        "lualatex" => Some("lualatex"),
        "pdflatex" => Some("pdflatex"),
        _ => None,
    }
}

pub fn detect_preferred_compiler(tex: &str) -> &'static str {
    static LUA_RE: OnceLock<Regex> = OnceLock::new();
    static XE_RE: OnceLock<Regex> = OnceLock::new();
    if let Some(engine) = declared_engine(tex) { return engine; }

    let lua = LUA_RE.get_or_init(|| {
        Regex::new(r"\\usepackage(?:\[[^\]]*\])?\{[^}]*\b(?:luacode|luatextra|luacolor)\b|\\directlua\b")
            .unwrap()
    });
    if lua.is_match(tex) {
        return "lualatex";
    }

    let xe = XE_RE.get_or_init(|| {
        Regex::new(r"\\usepackage(?:\[[^\]]*\])?\{[^}]*\b(?:fontspec|unicode-math|polyglossia|xeCJK|xltxtra|xunicode|mathspec)\b|\\documentclass(?:\[[^\]]*\])?\{(?:ctexart|ctexrep|ctexbook)\}|\\set(?:main|sans|mono)font\b")
            .unwrap()
    });
    if xe.is_match(tex) {
        return "xelatex";
    }

    "pdflatex"
}

pub fn looks_like_tex_log(log: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?im)This is (?:pdfTeX|XeTeX|LuaHBTeX|LuaTeX|e-TeX)|^!\s|LaTeX (?:Error|Warning)|\.tex:\d+:|Output written on|No pages of output|Emergency stop|Fatal error occurred|latexmk")
            .unwrap()
    });
    re.is_match(log)
}

pub fn has_definitive_local_syntax_error(log: &str) -> bool {
    static DEP_RE: OnceLock<Regex> = OnceLock::new();
    static SYN_RE: OnceLock<Regex> = OnceLock::new();
    let dep = DEP_RE.get_or_init(|| {
        Regex::new(r"(?i)not found|can't find|cannot find|font.*(?:missing|unavailable)|failed to (?:download|load)|format file")
            .unwrap()
    });
    let syn = SYN_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:Missing \$ inserted|Extra (?:\}|\$)|Runaway argument|Paragraph ended before|ended by \\end|Missing \\endcsname inserted|Illegal parameter number)")
            .unwrap()
    });
    !dep.is_match(log) && syn.is_match(log)
}

fn needs_unicode_engine(log: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)requires either XeTeX or LuaTeX|fontspec error|Package fontspec Error|cannot be used with pdfTeX|Unicode character .* not set up for use with LaTeX|Package (?:inputenc|utf8x) Error:|Command \\[^\s]+ unavailable in encoding|Invalid UTF-8 byte|Text line contains an invalid character")
            .unwrap()
    });
    re.is_match(log)
}

fn sanitize_tex_source(tex: &str) -> String {
    let stripped = tex.strip_prefix('\u{FEFF}').unwrap_or(tex);
    if stripped.contains('\r') {
        stripped.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        stripped.to_owned()
    }
}

fn is_file_referenced(tex: &str, name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return false;
    }
    if tex.contains(trimmed) {
        return true;
    }
    let stem = trimmed
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(trimmed);
    !stem.is_empty() && tex.contains(stem)
}

fn is_remote_env_or_package_error(log: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)File `[^']+\.(?:sty|cls|def|fd|clo|cfg|tex)' not found|can't find file|cannot find|font.*(?:missing|unavailable)|failed to (?:download|load)|format file|TeX capacity exceeded|out of memory|signal:\s*killed")
            .unwrap()
    });
    re.is_match(log)
}

async fn run_process(cmd: &str, args: &[&str], cwd: &Path, timeout: Duration) -> (i32, String, bool) {
    let mut command = Command::new(cmd);
    command
        .args(args)
        .current_dir(cwd)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);

    match tokio::time::timeout(timeout, command.output()).await {
        Ok(Ok(out)) => {
            let mut combined = String::from_utf8_lossy(&out.stdout).into_owned();
            combined.push_str(&String::from_utf8_lossy(&out.stderr));
            (out.status.code().unwrap_or(-1), combined, false)
        }
        Ok(Err(_)) => (-1, String::new(), false),
        Err(_) => (-1, String::new(), true),
    }
}

fn compatible_engine(preferred: &'static str, implicit: bool, installed: &[&'static str]) -> Option<&'static str> {
    if installed.contains(&preferred) {
        Some(preferred)
    } else if preferred == "xelatex" && installed.contains(&"tectonic") {
        Some("tectonic")
    } else if implicit && preferred == "pdflatex" {
        installed.first().copied()
    } else {
        None
    }
}

async fn detect_engine(preferred: &'static str, implicit: bool) -> Option<&'static str> {
    static CACHE: OnceLock<Vec<&'static str>> = OnceLock::new();
    if let Some(installed) = CACHE.get() {
        return compatible_engine(preferred, implicit, installed);
    }
    let tmp = tempfile::tempdir().ok()?;
    let mut installed = Vec::new();
    for &engine in ENGINES {
        let (code, _, _) = run_process(engine, &["--version"], tmp.path(), VERSION_TIMEOUT).await;
        if code == 0 {
            installed.push(engine);
        }
    }
    compatible_engine(preferred, implicit, CACHE.get_or_init(|| installed))
}

fn sanitize_relative_path(dir: &Path, name: &str) -> Option<PathBuf> {
    let normalized = name.replace('\\', "/");
    let rel = Path::new(normalized.trim_start_matches('/'));
    let mut clean = PathBuf::from(dir);
    for comp in rel.components() {
        match comp {
            Component::Normal(seg) => clean.push(seg),
            _ => return None,
        }
    }
    if clean.starts_with(dir) && clean != dir {
        Some(clean)
    } else {
        None
    }
}

fn remote_client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .user_agent("pdf-studio/1.0")
            .connect_timeout(REMOTE_CONNECT_TIMEOUT)
            .timeout(Duration::from_secs(50))
            .build()
            .expect("valid remote compiler client")
    })
}

fn build_texlive_multipart(
    tex: &str,
    files: &[LatexContextFile],
    compiler: &str,
) -> (String, Vec<u8>) {
    let mut boundary = "----PdfStudioTeXBoundary7MA4YWxkTrZu0gW".to_string();
    while tex.contains(&boundary) || files.iter().any(|f| f.content.contains(&boundary)) {
        boundary.push('X');
    }

    let mut body = Vec::with_capacity(tex.len() + 1024);
    let push_field = |buf: &mut Vec<u8>, name: &str, value: &str| {
        buf.extend_from_slice(b"--");
        buf.extend_from_slice(boundary.as_bytes());
        buf.extend_from_slice(b"\r\nContent-Disposition: form-data; name=\"");
        buf.extend_from_slice(name.as_bytes());
        buf.extend_from_slice(b"\"\r\n\r\n");
        buf.extend_from_slice(value.as_bytes());
        buf.extend_from_slice(b"\r\n");
    };

    push_field(&mut body, "filename[]", "document.tex");
    push_field(&mut body, "filecontents[]", tex);
    for f in files {
        let trimmed = f.name.trim();
        if !trimmed.is_empty() && trimmed != "document.tex" {
            push_field(&mut body, "filename[]", trimmed);
            push_field(&mut body, "filecontents[]", &f.content);
        }
    }
    push_field(&mut body, "engine", compiler);
    push_field(&mut body, "return", "pdf");
    body.extend_from_slice(b"--");
    body.extend_from_slice(boundary.as_bytes());
    body.extend_from_slice(b"--\r\n");

    (format!("multipart/form-data; boundary={boundary}"), body)
}

fn failure(status: u16, code: &str, message: impl Into<String>, log: &str) -> CompileOutcome {
    let message: String = message.into();
    CompileOutcome {
        status_code: status,
        json: Some(json!({"error": message, "code": code, "log": tail_log(log, 100), "retryable": status >= 500})),
        pdf: None,
        engine: None,
        via: None,
    }
}

fn no_pages() -> CompileOutcome {
    CompileOutcome { status_code: 204, json: None, pdf: None, engine: None, via: None }
}

fn compiled_without_pages(engine: &str, via: &'static str) -> CompileOutcome {
    use std::fmt::Write as _;

    // TeX succeeded without shipping a page; give the viewer a valid blank PDF.
    let mut pdf = String::from("%PDF-1.4\n");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> >>",
    ];
    let mut offsets = [0; 3];
    for (index, object) in objects.iter().enumerate() {
        offsets[index] = pdf.len();
        writeln!(pdf, "{} 0 obj\n{object}\nendobj", index + 1).unwrap();
    }
    let xref = pdf.len();
    pdf.push_str("xref\n0 4\n0000000000 65535 f\r\n");
    for offset in offsets {
        write!(pdf, "{offset:010} 00000 n\r\n").unwrap();
    }
    writeln!(pdf, "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF").unwrap();

    CompileOutcome {
        status_code: 200,
        json: None,
        pdf: Some(pdf.into_bytes()),
        engine: Some(engine.to_string()),
        via: Some(via),
    }
}

fn timeout_failure() -> CompileOutcome {
    failure(504, "COMPILATION_TIMEOUT", "The compiler did not finish within the time limit. Your source was not changed.", "COMPILATION_TIMEOUT")
}

fn compiler_log(body: &str) -> String {
    let Ok(data) = serde_json::from_str::<Value>(body) else { return body.to_owned() };
    if let Some(logs) = data.get("log_files") {
        let combined = match logs {
            Value::String(log) => log.clone(),
            Value::Object(entries) => entries.values().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"),
            _ => String::new(),
        };
        if !combined.trim().is_empty() { return combined; }
    }
    data.get("log").and_then(Value::as_str).or_else(|| data.get("error").and_then(Value::as_str)).unwrap_or("").to_owned()
}

fn classify_response(status: u16, bytes: Vec<u8>, compiler: &str, service: &str) -> CompileOutcome {
    if (200..300).contains(&status) && bytes.starts_with(b"%PDF-") {
        return CompileOutcome { status_code: 200, json: None, pdf: Some(bytes), engine: Some(compiler.into()), via: Some("remote") };
    }
    if status == 204 { return compiled_without_pages(compiler, "remote"); }
    if status == 504 { return timeout_failure(); }
    let log = compiler_log(&String::from_utf8_lossy(&bytes));
    if !matches!(status, 401 | 403 | 429 | 502 | 503) && looks_like_tex_log(&log) {
        if needs_unicode_engine(&log) || is_remote_env_or_package_error(&log) {
            return failure(424, "COMPILER_DEPENDENCY", format!("{service} could not satisfy a compiler, package, font, or input-file requirement. See the compiler log."), &log);
        }
        if has_no_tex_pages(&log) {
            return compiled_without_pages(compiler, "remote");
        }
        if has_fatal_tex_error(&log) {
            return failure(422, "SYNTAX_ERROR", "LaTeX compilation failed. See the compiler log.", &log);
        }
    }
    if is_compiler_timeout(&log) { return timeout_failure(); }
    failure(503, "COMPILER_UNAVAILABLE", format!("{service} did not return a PDF or a TeX diagnostic (HTTP {status}). Your source was not changed."), "")
}

async fn read_compile_response(request: reqwest::RequestBuilder, compiler: &str, service: &str) -> CompileOutcome {
    let response = async {
        let res = request.send().await?;
        let status = res.status().as_u16();
        Ok::<_, reqwest::Error>((status, res.bytes().await?))
    }.await;
    match response {
        Ok((status, bytes)) => classify_response(status, bytes.to_vec(), compiler, service),
        Err(err) if err.is_timeout() => timeout_failure(),
        Err(_) => failure(503, "COMPILER_UNAVAILABLE", format!("Could not reach {service} or read its response. Your source was not changed."), ""),
    }
}

async fn compile_remote_texlive(tex: &str, files: &[LatexContextFile], compiler: &str) -> CompileOutcome {
    // The public CGI accepts flat filenames only and reserves document.tex.
    // Only reject disallowed sibling names when the active document actually references them;
    // unreferenced workspace siblings are omitted so valid standalone .tex files still compile.
    let mut usable_files: Vec<LatexContextFile> = Vec::with_capacity(files.len());
    for f in files {
        let disallowed = f.name == "document.tex"
            || f.name.starts_with('.')
            || f.name.contains(['/', '\\', ' ', '\t', '\n', '\r']);
        if disallowed {
            if is_file_referenced(tex, &f.name) {
                return failure(424, "PROJECT_LAYOUT", "The backup compiler cannot accept this project's filenames. Use a dedicated compiler for nested paths, spaces or a sibling named document.tex.", "");
            }
            continue;
        }
        usable_files.push(f.clone());
    }
    let (mut content_type, mut body) = build_texlive_multipart(tex, &usable_files, compiler);
    if body.len() > 1_000_000 {
        let referenced_only: Vec<LatexContextFile> = usable_files
            .into_iter()
            .filter(|f| is_file_referenced(tex, &f.name))
            .collect();
        let (ct, b) = build_texlive_multipart(tex, &referenced_only, compiler);
        content_type = ct;
        body = b;
    }
    if body.len() > 1_000_000 {
        return failure(424, "PROJECT_SIZE", "This project exceeds the public backup compiler's 1 MB form limit. Use a dedicated compiler for larger projects.", "");
    }
    let request = remote_client().post(FALLBACK_REMOTE_COMPILER_URL).timeout(FALLBACK_REMOTE_TIMEOUT)
        .header(reqwest::header::CONTENT_TYPE, content_type).body(body);
    read_compile_response(request, compiler, "TeXLive.net").await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Provider { Dedicated, YtoTech, TexLive }

fn provider_order(dedicated: bool, cooldown: bool) -> &'static [Provider] {
    use Provider::*;
    if dedicated { &[Dedicated] } else if cooldown { &[TexLive, YtoTech] } else { &[YtoTech, TexLive] }
}

fn valid_context_paths(files: &[LatexContextFile]) -> bool {
    let mut names = std::collections::HashSet::new();
    files.iter().all(|file| {
        let path = Path::new(&file.name);
        !file.name.trim().is_empty() && !file.name.contains('\\')
            && !file.name.chars().any(char::is_control)
            && path.components().all(|c| matches!(c, Component::Normal(_)))
            && names.insert(path)
    })
}

fn public_compilers_allowed() -> bool {
    matches!(std::env::var("LATEX_ALLOW_PUBLIC_COMPILERS").as_deref(), Ok("1"))
}

pub fn compile_remote<'a>(
    tex: &'a str,
    files: &'a [LatexContextFile],
    compiler: &'static str,
    tried_fallback: bool,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = CompileOutcome> + Send + 'a>> {
    Box::pin(async move {
        let job = async {
            if !valid_context_paths(files) {
                return failure(400, "INVALID_FILES", "Project files must have distinct relative paths within the project.", "");
            }
            let dedicated = match std::env::var("LATEX_COMPILER_URL") {
                Ok(value) => match reqwest::Url::parse(value.trim()) {
                    Ok(url) if url.scheme() == "https" && url.host_str().is_some() && url.username().is_empty() && url.password().is_none() => Some(url),
                    _ => return failure(503, "COMPILER_CONFIGURATION", "The dedicated compiler URL must be an HTTPS compile endpoint.", ""),
                },
                Err(std::env::VarError::NotPresent) => None,
                Err(_) => return failure(503, "COMPILER_CONFIGURATION", "The dedicated compiler URL is invalid.", ""),
            };
            if dedicated.is_none() && !public_compilers_allowed() {
                return failure(
                    503,
                    "PRIVATE_COMPILER_REQUIRED",
                    "No compatible local TeX engine completed this job. Install the required engine or configure a private compiler. The project was not sent to a public compiler.",
                    "",
                );
            }
            let mut previous: Option<CompileOutcome> = None;
            let mut selected = compiler;
            for &provider in provider_order(dedicated.is_some(), is_ytotech_cooling_down()) {
                let mut result = loop {
                    let outcome = match provider {
                        Provider::TexLive => compile_remote_texlive(tex, files, selected).await,
                        Provider::YtoTech | Provider::Dedicated => {
                            compile_json_endpoint(tex, files, selected, dedicated.as_ref()).await
                        }
                    };
                    let log = outcome.json.as_ref().and_then(|v| v["log"].as_str()).unwrap_or("");
                    if matches!(outcome.status_code, 422 | 424) && !tried_fallback && selected == "pdflatex" && declared_engine(tex).is_none() && needs_unicode_engine(log) {
                        selected = "xelatex";
                        continue;
                    }
                    break outcome;
                };
                if provider == Provider::YtoTech {
                    if result.status_code >= 500 { mark_ytotech_unhealthy(); } else { clear_ytotech_cooldown(); }
                }
                if dedicated.is_some() || matches!(result.status_code, 200 | 204) { return result; }
                if let Some(first) = previous.take() {
                    // Prefer a concrete TeX diagnostic or project/engine limitation over a backup gateway/layout error.
                    if first.status_code == 422 && result.status_code != 422 { return first; }
                    if first.status_code == 424 && result.status_code != 424 { return first; }
                    if let (Some(first_error), Some(last)) = (first.json.as_ref().and_then(|v| v["error"].as_str()), result.json.as_mut()) {
                        let last_error = last["error"].as_str().unwrap_or("");
                        last["error"] = json!(format!("{first_error} {last_error}"));
                    }
                    return result;
                }
                previous = Some(result);
            }
            unreachable!("both public compilers were attempted")
        };
        tokio::time::timeout(Duration::from_secs(90), job).await.unwrap_or_else(|_| timeout_failure())
    })
}

fn main_filename(files: &[LatexContextFile]) -> String {
    let mut name = "main.tex".to_owned();
    while files.iter().any(|f| Path::new(&f.name) == Path::new(&name)) { name.insert(0, '_'); }
    name
}

async fn compile_json_endpoint(tex: &str, files: &[LatexContextFile], compiler: &str, dedicated: Option<&reqwest::Url>) -> CompileOutcome {
    let mut resources = vec![json!({"main": true, "path": main_filename(files), "content": tex})];
    resources.extend(files.iter().map(|f| json!({"path": &f.name, "content": &f.content})));
    let payload = json!({"compiler": compiler, "resources": resources, "options": {"response": {"log_files_on_failure": true}}});
    let (request, service) = if let Some(url) = dedicated {
        // Don't forward documents or credentials to redirect targets or public fallback services.
        static PRIVATE: OnceLock<Client> = OnceLock::new();
        let client = PRIVATE.get_or_init(|| Client::builder().connect_timeout(REMOTE_CONNECT_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none()).build().expect("valid dedicated client"));
        let mut request = client.post(url.clone()).timeout(Duration::from_secs(85));
        if let Ok(token) = std::env::var("LATEX_COMPILER_TOKEN") { request = request.bearer_auth(token); }
        (request, "The dedicated LaTeX compiler")
    } else {
        (remote_client().post(REMOTE_COMPILER_URL).timeout(PRIMARY_REMOTE_TIMEOUT), "YtoTech")
    };
    read_compile_response(request.json(&payload), compiler, service).await
}

async fn compile_latex_uncached(tex: &str, files: &[LatexContextFile]) -> CompileOutcome {
    if tex.len() > MAX_TEX_BYTES {
        return CompileOutcome {
            status_code: 413,
            json: Some(json!({ "error": "LaTeX source exceeds the 4 MB limit." })),
            pdf: None,
            engine: None,
            via: None,
        };
    }

    if !valid_context_paths(files) {
        return failure(400, "INVALID_FILES", "Project files must have distinct relative paths within the project.", "");
    }
    let clean_tex = sanitize_tex_source(tex);
    let tex = clean_tex.as_str();
    let clean_files: Vec<LatexContextFile> = files
        .iter()
        .map(|f| LatexContextFile {
            name: f.name.clone(),
            content: sanitize_tex_source(&f.content),
        })
        .collect();
    let files = clean_files.as_slice();
    if tex.trim().is_empty() {
        return no_pages();
    }
    let preferred = detect_preferred_compiler(tex);
    if std::env::var_os("LATEX_COMPILER_URL").is_some() || main_filename(files) != "main.tex" {
        return compile_remote(tex, files, preferred, false).await;
    }
    if let Some(engine) = detect_engine(preferred, declared_engine(tex).is_none()).await {
        if let Ok(dir) = tempfile::tempdir() {
            let root = dir.path();
            let _ = tokio::fs::write(root.join("main.tex"), tex).await;
            for f in files {
                if f.name != "main.tex" {
                    if let Some(dest) = sanitize_relative_path(root, &f.name) {
                        if let Some(parent) = dest.parent() {
                            let _ = tokio::fs::create_dir_all(parent).await;
                        }
                        let _ = tokio::fs::write(dest, &f.content).await;
                    }
                }
            }

            let mut output = String::new();
            let mut finished = false;
            let mut timed_out_any = false;

            static RERUN_RE: OnceLock<Regex> = OnceLock::new();
            let rerun_re = RERUN_RE.get_or_init(|| {
                Regex::new(r"(?i)rerun|labels? may have changed|no file main\.(toc|lof|lot|aux)")
                    .unwrap()
            });

            for _ in 0..3 {
                let args: &[&str] = if engine == "tectonic" {
                    &["--untrusted", "--keep-logs", "main.tex"]
                } else {
                    &["-no-shell-escape", "-interaction=nonstopmode", "-file-line-error", "main.tex"]
                };
                let (code, run_out, timed_out) = run_process(engine, args, root, COMPILE_TIMEOUT).await;
                timed_out_any |= timed_out;
                finished = code == 0 && !timed_out;
                let needs_rerun = engine != "tectonic" && !timed_out && rerun_re.is_match(&run_out);
                output.push_str(&run_out);
                if timed_out || !needs_rerun { break; }
            }

            if !timed_out_any && (finished || !has_definitive_local_syntax_error(&output)) {
                if let Ok(pdf) = tokio::fs::read(root.join("main.pdf")).await {
                    if pdf.starts_with(b"%PDF-") {
                        return CompileOutcome {
                            status_code: 200,
                            json: None,
                            pdf: Some(pdf),
                            engine: Some(engine.to_string()),
                            via: Some("server"),
                        };
                    }
                }
            }

            if finished && has_no_tex_pages(&output) {
                return compiled_without_pages(engine, "server");
            }

            if timed_out_any && !public_compilers_allowed() {
                return timeout_failure();
            }

            if has_definitive_local_syntax_error(&output) || !public_compilers_allowed() {
                return CompileOutcome {
                    status_code: 422,
                    json: Some(json!({
                        "error": "LaTeX compilation failed.",
                        "log": tail_log(&output, 100),
                    })),
                    pdf: None,
                    engine: Some(engine.to_string()),
                    via: Some("server"),
                };
            }

            let remote = compile_remote(tex, files, preferred, false).await;
            if remote.status_code == 200 && remote.pdf.is_some() {
                return remote;
            }
            if remote.status_code != 422 {
                return remote;
            }
            let err_msg = remote
                .json
                .as_ref()
                .and_then(|j| j.get("error"))
                .and_then(Value::as_str)
                .unwrap_or("LaTeX compilation failed.");
            let log_msg = remote
                .json
                .as_ref()
                .and_then(|j| j.get("log"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| tail_log(&output, 100));
            return CompileOutcome {
                status_code: 422,
                json: Some(json!({ "error": err_msg, "log": log_msg })),
                pdf: None,
                engine: None,
                via: None,
            };
        }
    }

    compile_remote(tex, files, detect_preferred_compiler(tex), false).await
}

pub async fn compile_latex(tex: Option<&str>, files: &[LatexContextFile]) -> CompileOutcome {
    static SUCCESS_CACHE: OnceLock<Mutex<HashMap<String, (Instant, CompileOutcome)>>> =
        OnceLock::new();
    static FAILURE_CACHE: OnceLock<Mutex<HashMap<String, (Instant, CompileOutcome)>>> =
        OnceLock::new();
    let Some(tex_str) = tex else {
        return CompileOutcome {
            status_code: 400,
            json: Some(json!({ "error": "Request body must include a non-empty `tex` string." })),
            pdf: None,
            engine: None,
            via: None,
        };
    };
    if tex_str.len() > MAX_TEX_BYTES {
        return compile_latex_uncached(tex_str, files).await;
    }

    let mut hasher = Sha256::new();
    hasher.update(tex_str.as_bytes());
    if let Ok(serialized) = serde_json::to_vec(files) {
        hasher.update(&serialized);
    }
    let key = hex::encode(hasher.finalize());

    let success_cache = SUCCESS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut guard) = success_cache.lock() {
        guard.retain(|_, (exp, _)| *exp > Instant::now());
        if let Some((_, hit)) = guard.get(&key) {
            return hit.clone();
        }
    }

    let cache = FAILURE_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut guard) = cache.lock() {
        guard.retain(|_, (exp, _)| *exp > Instant::now());
        if let Some((_, hit)) = guard.get(&key) {
            return hit.clone();
        }
    }

    let result = tokio::time::timeout(Duration::from_secs(90), compile_latex_uncached(tex_str, files))
        .await.unwrap_or_else(|_| timeout_failure());
    if result.status_code == 204 || (result.status_code == 200 && result.pdf.is_some()) {
        if let Ok(mut guard) = success_cache.lock() {
            if guard.len() >= SUCCESS_CACHE_MAX {
                if let Some(first_k) = guard.keys().next().cloned() {
                    guard.remove(&first_k);
                }
            }
            guard.insert(key, (Instant::now() + SUCCESS_CACHE_TTL, result.clone()));
        }
        return result;
    }

    let log = result
        .json
        .as_ref()
        .and_then(|j| j.get("log"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if result.status_code == 422 && has_fatal_tex_error(log) && !is_compiler_timeout(log) {
        if let Ok(mut guard) = cache.lock() {
            if guard.len() >= 32 {
                if let Some(first_k) = guard.keys().next().cloned() {
                    guard.remove(&first_k);
                }
            }
            guard.insert(key, (Instant::now() + Duration::from_secs(30), result.clone()));
        }
    }
    result
}

#[cfg(test)]
mod compiler_regressions {
    use super::*;

    fn file(name: &str) -> LatexContextFile {
        LatexContextFile { name: name.into(), content: "included content".into() }
    }

    #[test]
    fn dedicated_jobs_never_use_public_providers() {
        for cooldown in [false, true] {
            assert_eq!(provider_order(true, cooldown), &[Provider::Dedicated]);
        }
        assert_eq!(provider_order(false, false), &[Provider::YtoTech, Provider::TexLive]);
        assert_eq!(provider_order(false, true), &[Provider::TexLive, Provider::YtoTech]);
    }

    #[test]
    fn explicit_luatex_is_not_substituted_with_a_different_engine() {
        let engine = detect_preferred_compiler("% !TeX program = lualatex\n\\usepackage{fontspec}");
        assert_eq!(compatible_engine(engine, false, &["tectonic", "xelatex"]), None);
        assert_eq!(compatible_engine(engine, false, &["xelatex", "lualatex"]), Some("lualatex"));
    }

    #[test]
    fn preserve_sibling_main_file_and_reject_ambiguous_paths() {
        let files = [file("main.tex"), file("_main.tex")];
        assert_eq!(main_filename(&files), "__main.tex");
        let (_, form) = build_texlive_multipart("body", &files, "pdflatex");
        assert!(String::from_utf8(form).unwrap().contains("\r\nmain.tex\r\n"));
        assert!(valid_context_paths(&[file("chapters/intro.tex")]));
        assert!(!valid_context_paths(&[file("../outside.tex")]));
        assert!(!valid_context_paths(&[file("same.tex"), file("same.tex")]));
    }

    #[test]
    fn successful_no_page_compiles_return_a_blank_pdf_but_fatal_errors_do_not() {
        let check = |status, body: &[u8]| classify_response(status, body.to_vec(), "pdflatex", "test");
        let no_pages = br#"{"log_files":{"main.log":"This is pdfTeX\nNo pages of output.\nTranscript written on main.log."}}"#;
        for outcome in [check(422, no_pages), check(204, b""), compiled_without_pages("pdflatex", "server")] {
            assert_eq!(outcome.status_code, 200);
            assert_eq!(outcome.engine.as_deref(), Some("pdflatex"));
            let pdf = String::from_utf8(outcome.pdf.unwrap()).unwrap();
            assert!(pdf.starts_with("%PDF-"));
            assert!(pdf.contains("/Kids [3 0 R] /Count 1"));
            let xref: usize = pdf.split_once("startxref\n").unwrap().1.lines().next().unwrap().parse().unwrap();
            assert_eq!(&pdf[xref..xref + 4], "xref");
            let entries: Vec<_> = pdf[xref..].lines().skip(3).take(3).collect();
            assert_eq!(entries.len(), 3);
            for (index, entry) in entries.iter().enumerate() {
                let offset: usize = entry[..10].parse().unwrap();
                let object_header = format!("{} 0 obj\n", index + 1);
                assert!(pdf[offset..].starts_with(object_header.as_str()));
            }
        }
        let failed = check(422, b"! Undefined control sequence.\nNo pages of output.");
        assert_eq!(failed.status_code, 422);
        assert!(failed.pdf.is_none());
    }

    #[test]
    fn distinguish_pdfs_project_errors_and_outages() {
        let check = |status, body: &[u8]| classify_response(status, body.to_vec(), "pdflatex", "test");
        let pdf = b"%PDF-1.7\n";
        let success = check(200, pdf);
        assert_eq!(success.status_code, 200);
        assert_eq!(success.pdf.as_deref(), Some(pdf.as_slice()));
        assert_eq!(check(200, b"<html>Maintenance</html>").status_code, 503);
        assert_eq!(check(502, b"Bad Gateway").status_code, 503);
        assert_eq!(check(504, b"").status_code, 504);
        let missing = check(200, b"! LaTeX Error: File `custom.sty' not found.");
        assert_eq!(missing.status_code, 424);
        assert!(missing.json.unwrap()["log"].as_str().unwrap().contains("custom.sty"));
        let syntax = check(400, br#"{"log_files":{"main.log":"! Missing $ inserted.\n!  ==> Fatal error occurred, no output PDF file produced!"}}"#);
        assert_eq!(syntax.status_code, 422);
    }
}
