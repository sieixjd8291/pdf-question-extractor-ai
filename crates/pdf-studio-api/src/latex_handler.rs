use pdf_studio_core::latex_repair::{has_fatal_tex_error, is_compiler_timeout, LatexContextFile};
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

pub fn detect_preferred_compiler(tex: &str) -> &'static str {
    static MAGIC_RE: OnceLock<Regex> = OnceLock::new();
    static LUA_RE: OnceLock<Regex> = OnceLock::new();
    static XE_RE: OnceLock<Regex> = OnceLock::new();

    let magic = MAGIC_RE
        .get_or_init(|| Regex::new(r"(?im)^\s*%\s*!\s*TEX\s+(?:TS-)?program\s*=\s*(\w+)").unwrap());
    if let Some(caps) = magic.captures(tex) {
        match caps[1].to_ascii_lowercase().as_str() {
            "xelatex" => return "xelatex",
            "lualatex" => return "lualatex",
            "pdflatex" => return "pdflatex",
            _ => {}
        }
    }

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
        Regex::new(r"(?i)requires either XeTeX or LuaTeX|fontspec error|Package fontspec Error|cannot be used with pdfTeX|Unicode character .* not set up for use with LaTeX|Invalid UTF-8 byte")
            .unwrap()
    });
    re.is_match(log)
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

async fn detect_engine() -> Option<&'static str> {
    static CACHE: OnceLock<Mutex<Option<(Instant, Option<&'static str>)>>> = OnceLock::new();
    let lock = CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some((checked_at, cached)) = *guard {
            if checked_at.elapsed() < Duration::from_secs(600) {
                return cached;
            }
        }
    }

    let Ok(tmp) = tempfile::tempdir() else {
        return None;
    };
    let mut found = None;
    for &engine in ENGINES {
        let (code, _, timed_out) = run_process(engine, &["--version"], tmp.path(), VERSION_TIMEOUT).await;
        if code == 0 && !timed_out {
            found = Some(engine);
            break;
        }
    }

    if let Ok(mut guard) = lock.lock() {
        *guard = Some((Instant::now(), found));
    }
    found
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
        if !trimmed.is_empty() && trimmed != "main.tex" && trimmed != "document.tex" {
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

fn compile_remote_texlive<'a>(
    tex: &'a str,
    files: &'a [LatexContextFile],
    compiler: &'static str,
    tried_unicode_fallback: bool,
    tried_retry: bool,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = CompileOutcome> + Send + 'a>> {
    Box::pin(async move {
        let (content_type, body) = build_texlive_multipart(tex, files, compiler);
        match remote_client()
            .post(FALLBACK_REMOTE_COMPILER_URL)
            .timeout(FALLBACK_REMOTE_TIMEOUT)
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .header(reqwest::header::ACCEPT, "application/pdf, text/plain, */*")
            .body(body)
            .send()
            .await
        {
            Ok(res) => {
                let status = res.status();
                let bytes = res.bytes().await.unwrap_or_default().to_vec();
                if status.is_success() && bytes.starts_with(b"%PDF-") {
                    return CompileOutcome {
                        status_code: 200,
                        json: None,
                        pdf: Some(bytes),
                        engine: Some(compiler.to_string()),
                        via: Some("remote"),
                    };
                }

                let log = String::from_utf8_lossy(&bytes).into_owned();
                if looks_like_tex_log(&log) && has_fatal_tex_error(&log) {
                    if !tried_unicode_fallback
                        && compiler == "pdflatex"
                        && needs_unicode_engine(&log)
                    {
                        return compile_remote_texlive(tex, files, "xelatex", true, tried_retry)
                            .await;
                    }
                    return CompileOutcome {
                        status_code: 422,
                        json: Some(json!({
                            "error": "LaTeX compilation failed.",
                            "code": "SYNTAX_ERROR",
                            "retryable": false,
                            "log": tail_log(&log, 100),
                        })),
                        pdf: None,
                        engine: None,
                        via: None,
                    };
                }

                if !tried_retry && matches!(status.as_u16(), 429 | 500 | 502 | 503) {
                    tokio::time::sleep(Duration::from_millis(400)).await;
                    return compile_remote_texlive(
                        tex,
                        files,
                        compiler,
                        tried_unicode_fallback,
                        true,
                    )
                    .await;
                }

                CompileOutcome {
                    status_code: 503,
                    json: Some(json!({
                        "error": format!(
                            "The backup online LaTeX compiler is temporarily unavailable (HTTP {}). Your source was not changed.",
                            status.as_u16()
                        ),
                        "code": "COMPILER_UNAVAILABLE",
                        "retryable": true,
                    })),
                    pdf: None,
                    engine: None,
                    via: None,
                }
            }
            Err(err) => {
                let is_timeout = err.is_timeout();
                if !tried_retry && !is_timeout {
                    tokio::time::sleep(Duration::from_millis(400)).await;
                    return compile_remote_texlive(
                        tex,
                        files,
                        compiler,
                        tried_unicode_fallback,
                        true,
                    )
                    .await;
                }
                let mut body = json!({
                    "error": if is_timeout {
                        "LaTeX compilation service timed out. Please try again.".to_string()
                    } else {
                        "The online LaTeX compiler is temporarily unreachable. Your source was not changed.".to_string()
                    },
                    "code": if is_timeout { "COMPILATION_TIMEOUT" } else { "COMPILER_UNAVAILABLE" },
                    "retryable": true,
                });
                if is_timeout {
                    body["log"] = json!("COMPILATION_TIMEOUT");
                }
                CompileOutcome {
                    status_code: if is_timeout { 504 } else { 503 },
                    json: Some(body),
                    pdf: None,
                    engine: None,
                    via: None,
                }
            }
        }
    })
}

pub fn compile_remote<'a>(
    tex: &'a str,
    files: &'a [LatexContextFile],
    compiler: &'static str,
    tried_fallback: bool,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = CompileOutcome> + Send + 'a>> {
    Box::pin(async move {
        // When primary upstream recently returned gateway/network failures, try backup first
        // to avoid burning request budget on a downed service.
        if !tried_fallback && is_ytotech_cooling_down() {
            let backup = compile_remote_texlive(tex, files, compiler, false, false).await;
            if backup.status_code == 200 || backup.status_code == 422 {
                return backup;
            }
        }

        let mut resources = vec![json!({ "main": true, "path": "main.tex", "content": tex })];
        for f in files {
            if f.name != "main.tex" {
                resources.push(json!({ "path": f.name, "content": f.content }));
            }
        }

        let payload = json!({
            "compiler": compiler,
            "resources": resources,
            "options": {
                "response": { "log_files_on_failure": true }
            }
        });

        match remote_client()
            .post(REMOTE_COMPILER_URL)
            .timeout(PRIMARY_REMOTE_TIMEOUT)
            .header(
                reqwest::header::ACCEPT,
                "application/pdf, application/json, text/plain, */*",
            )
            .json(&payload)
            .send()
            .await
        {
            Ok(res) => {
                let status = res.status();
                if status.is_success() {
                    let bytes = res.bytes().await.unwrap_or_default().to_vec();
                    if bytes.starts_with(b"%PDF-") {
                        clear_ytotech_cooldown();
                        return CompileOutcome {
                            status_code: 200,
                            json: None,
                            pdf: Some(bytes),
                            engine: Some(compiler.to_string()),
                            via: Some("remote"),
                        };
                    }
                    let backup = compile_remote_texlive(tex, files, compiler, false, false).await;
                    if backup.status_code == 200 || backup.status_code == 422 {
                        return backup;
                    }
                    return CompileOutcome {
                        status_code: 503,
                        json: Some(json!({
                            "error": "The online LaTeX compiler returned an invalid PDF. Your source was not changed.",
                            "code": "COMPILER_UNAVAILABLE",
                            "retryable": true,
                        })),
                        pdf: None,
                        engine: None,
                        via: None,
                    };
                }

                let detail = res.text().await.unwrap_or_default();
                let mut log = detail.clone();
                if let Ok(parsed) = serde_json::from_str::<Value>(&detail) {
                    let captured = match parsed.get("log_files") {
                        Some(Value::String(s)) => s.clone(),
                        Some(Value::Object(map)) => map
                            .values()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join("\n"),
                        _ => String::new(),
                    };
                    if !captured.is_empty() {
                        log = captured;
                    } else if let Some(s) = parsed
                        .get("log")
                        .and_then(Value::as_str)
                        .or_else(|| parsed.get("error").and_then(Value::as_str))
                    {
                        log = s.to_string();
                    }
                }

                let timed_out = status.as_u16() == 504
                    || log.to_ascii_lowercase().contains("compilation_timeout")
                    || log.to_ascii_lowercase().contains("compilation timed out");
                if timed_out {
                    mark_ytotech_unhealthy();
                    let backup = compile_remote_texlive(tex, files, compiler, false, false).await;
                    if backup.status_code == 200 || backup.status_code == 422 {
                        return backup;
                    }
                    return CompileOutcome {
                        status_code: 504,
                        json: Some(json!({
                            "error": "The online LaTeX compiler timed out. Please try again in a moment.",
                            "code": "COMPILATION_TIMEOUT",
                            "retryable": true,
                            "log": "COMPILATION_TIMEOUT",
                        })),
                        pdf: None,
                        engine: None,
                        via: None,
                    };
                }

                if !looks_like_tex_log(&log) {
                    if matches!(status.as_u16(), 429 | 500 | 502 | 503) {
                        mark_ytotech_unhealthy();
                    }
                    let backup = compile_remote_texlive(tex, files, compiler, false, false).await;
                    if backup.status_code == 200 || backup.status_code == 422 {
                        return backup;
                    }
                    return CompileOutcome {
                        status_code: 503,
                        json: Some(json!({
                            "error": format!(
                                "The online LaTeX compiler is temporarily unavailable (HTTP {}). Your source was not changed.",
                                status.as_u16()
                            ),
                            "code": "COMPILER_UNAVAILABLE",
                            "retryable": true,
                        })),
                        pdf: None,
                        engine: None,
                        via: None,
                    };
                }

                clear_ytotech_cooldown();
                if !tried_fallback && compiler == "pdflatex" && needs_unicode_engine(&log) {
                    return compile_remote(tex, files, "xelatex", true).await;
                }

                // If primary upstream failed due to a missing package/font/capacity limit
                // or returned a truncated log without a fatal TeX error, fall back to
                // texlive.net (full TeX Live) before claiming a syntax error.
                if is_remote_env_or_package_error(&log) || !has_fatal_tex_error(&log) {
                    let backup = compile_remote_texlive(tex, files, compiler, false, false).await;
                    if backup.status_code == 200 || backup.status_code == 422 {
                        return backup;
                    }
                    if !has_fatal_tex_error(&log) {
                        return backup;
                    }
                }

                CompileOutcome {
                    status_code: 422,
                    json: Some(json!({
                        "error": "LaTeX compilation failed.",
                        "code": "SYNTAX_ERROR",
                        "retryable": false,
                        "log": tail_log(&log, 100),
                    })),
                    pdf: None,
                    engine: None,
                    via: None,
                }
            }
            Err(err) => {
                mark_ytotech_unhealthy();
                let backup = compile_remote_texlive(tex, files, compiler, false, false).await;
                if backup.status_code == 200 || backup.status_code == 422 {
                    return backup;
                }
                let is_timeout = err.is_timeout();
                let mut body = json!({
                    "error": if is_timeout {
                        "LaTeX compilation service timed out. Please try again.".to_string()
                    } else {
                        "The online LaTeX compiler is temporarily unreachable. Your source was not changed.".to_string()
                    },
                    "code": if is_timeout { "COMPILATION_TIMEOUT" } else { "COMPILER_UNAVAILABLE" },
                    "retryable": true,
                });
                if is_timeout {
                    body["log"] = json!("COMPILATION_TIMEOUT");
                }
                CompileOutcome {
                    status_code: if is_timeout { 504 } else { 503 },
                    json: Some(body),
                    pdf: None,
                    engine: None,
                    via: None,
                }
            }
        }
    })
}

async fn compile_latex_uncached(tex: &str, files: &[LatexContextFile]) -> CompileOutcome {
    if tex.trim().is_empty() {
        return CompileOutcome {
            status_code: 400,
            json: Some(json!({ "error": "Request body must include a non-empty `tex` string." })),
            pdf: None,
            engine: None,
            via: None,
        };
    }
    if tex.len() > MAX_TEX_BYTES {
        return CompileOutcome {
            status_code: 413,
            json: Some(json!({ "error": "LaTeX source exceeds the 4 MB limit." })),
            pdf: None,
            engine: None,
            via: None,
        };
    }

    if let Some(engine) = detect_engine().await {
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

            let preferred = detect_preferred_compiler(tex);
            let unicode_only = preferred != "pdflatex" && engine == "pdflatex";
            let mut output = String::new();
            let mut timed_out = false;

            static RERUN_RE: OnceLock<Regex> = OnceLock::new();
            let rerun_re = RERUN_RE.get_or_init(|| {
                Regex::new(r"(?i)rerun|labels? may have changed|no file main\.(toc|lof|lot|aux)")
                    .unwrap()
            });

            if !unicode_only {
                for _ in 0..3 {
                    let args: &[&str] = if engine == "tectonic" {
                        &["--keep-logs", "main.tex"]
                    } else {
                        &["-interaction=nonstopmode", "-file-line-error", "main.tex"]
                    };
                    let (_, run_out, t_out) = run_process(engine, args, root, COMPILE_TIMEOUT).await;
                    let needs_rerun = engine != "tectonic" && rerun_re.is_match(&run_out);
                    output.push_str(&run_out);
                    if t_out {
                        timed_out = true;
                        break;
                    }
                    if !needs_rerun {
                        break;
                    }
                }
            }

            if !timed_out && !unicode_only {
                if let Ok(pdf) = tokio::fs::read(root.join("main.pdf")).await {
                    if !pdf.is_empty() {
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

            if has_definitive_local_syntax_error(&output) {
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

    let result = compile_latex_uncached(tex_str, files).await;
    if result.status_code == 200 && result.pdf.is_some() {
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
