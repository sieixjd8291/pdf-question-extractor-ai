use regex::Regex;
use reqwest::Client;
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::Duration;

const GEMINI_API_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";
const ORIENTATION_CANDIDATE_ANGLES: [u16; 4] = [0, 90, 180, 270];
const ORIENTATION_MAX_OUTPUT_TOKENS: u32 = 4096;

pub fn gemini_model_chain() -> Vec<String> {
    let primary = std::env::var("GEMINI_PRIMARY_MODEL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "gemini-3.5-flash-lite".to_string());
    let mut chain = vec![primary];
    for fallback in [
        "gemini-3.5-flash-lite",
        "gemini-3.1-flash-lite-preview",
        "gemini-2.5-flash-lite",
        "gemini-2.5-flash",
    ] {
        if !chain.iter().any(|m| m == fallback) {
            chain.push(fallback.to_string());
        }
    }
    chain
}

#[derive(Debug, Clone)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
}

impl ApiError {
    pub fn missing_key() -> Self {
        Self {
            status: 401,
            message: "No Gemini API key available. Get a 100% free Gemini API key at Google AI Studio (aistudio.google.com/apikey) and paste it in Settings, or add GEMINI_API_KEY in your Vercel Environment Variables.".to_string(),
        }
    }

    pub fn invalid_payload(msg: impl Into<String>) -> Self {
        Self {
            status: 400,
            message: msg.into(),
        }
    }

    pub fn model_chain(msg: impl Into<String>) -> Self {
        Self {
            status: 502,
            message: msg.into(),
        }
    }
}

pub struct AiHandlerResult {
    pub json: Value,
    pub model_used: Option<String>,
}

pub fn resolve_api_key(request_key: Option<&str>, env_key: Option<&str>) -> Result<String, ApiError> {
    let key = request_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| env_key.map(str::trim).filter(|s| !s.is_empty()));
    match key {
        Some(k) => Ok(k.to_string()),
        None => Err(ApiError::missing_key()),
    }
}

fn clean_base64(image_data: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^data:image/[a-zA-Z0-9+.-]+;base64,").unwrap());
    re.replace(image_data, "").into_owned()
}

fn is_auth_error(msg: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)API_KEY_INVALID|API key not valid|PERMISSION_DENIED|UNAUTHENTICATED")
            .unwrap()
    });
    re.is_match(msg)
}

#[derive(Default, Clone)]
pub struct GeminiCallConfig {
    pub response_mime_type: Option<&'static str>,
    pub response_schema: Option<Value>,
    pub max_output_tokens: Option<u32>,
    pub temperature: Option<f64>,
    pub timeout_ms: Option<u64>,
    pub thinking_level: Option<&'static str>,
}

fn http_client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .user_agent("aistudio-build")
            .build()
            .expect("valid reqwest client")
    })
}

fn build_thinking_config(model: &str, thinking_level: Option<&str>) -> Option<Value> {
    let lower = model.to_ascii_lowercase();
    match thinking_level {
        Some(level) => {
            let norm = level.trim().to_ascii_lowercase();
            if lower.contains("gemini-3") {
                let lvl = match norm.as_str() {
                    "high" => "HIGH",
                    "low" => "LOW",
                    "minimal" => "MINIMAL",
                    _ => "MEDIUM",
                };
                Some(json!({ "thinkingLevel": lvl }))
            } else if lower.contains("gemini-2.5") {
                let budget = match norm.as_str() {
                    "high" => 8192,
                    "low" => 1024,
                    "minimal" => 0,
                    _ => 4096,
                };
                Some(json!({ "thinkingBudget": budget }))
            } else {
                None
            }
        }
        None => {
            if lower.contains("gemini-2.5") {
                Some(json!({ "thinkingBudget": 0 }))
            } else {
                None
            }
        }
    }
}

pub async fn call_gemini(
    api_key: &str,
    model: &str,
    parts: Vec<Value>,
    config: &GeminiCallConfig,
) -> Result<String, String> {
    let mut gen_cfg = serde_json::Map::new();
    if let Some(mime) = config.response_mime_type {
        gen_cfg.insert("responseMimeType".to_string(), Value::String(mime.to_string()));
    }
    if let Some(schema) = &config.response_schema {
        gen_cfg.insert("responseSchema".to_string(), schema.clone());
    }
    if let Some(max_tok) = config.max_output_tokens {
        gen_cfg.insert("maxOutputTokens".to_string(), json!(max_tok));
    }
    if let Some(temp) = config.temperature {
        gen_cfg.insert("temperature".to_string(), json!(temp));
    }
    let has_thinking_cfg = if let Some(tc) = build_thinking_config(model, config.thinking_level) {
        gen_cfg.insert("thinkingConfig".to_string(), tc);
        true
    } else {
        false
    };

    let mut payload = json!({
        "contents": [{ "role": "user", "parts": parts }]
    });
    if !gen_cfg.is_empty() {
        payload["generationConfig"] = Value::Object(gen_cfg.clone());
    }

    let url = format!("{GEMINI_API_BASE}/models/{model}:generateContent");
    let timeout = Duration::from_millis(config.timeout_ms.unwrap_or(20_000));

    let resp = http_client()
        .post(&url)
        .header("Content-Type", "application/json")
        .header("x-goog-api-key", api_key)
        .timeout(timeout)
        .json(&payload)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    let mut status = resp.status();
    let mut data: Value = resp.json().await.unwrap_or_else(|_| json!({}));

    if !status.is_success() && status.as_u16() == 400 && has_thinking_cfg {
        let msg = data
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("");
        let lower_msg = msg.to_ascii_lowercase();
        if lower_msg.contains("thinking") || lower_msg.contains("unknown name") {
            gen_cfg.remove("thinkingConfig");
            if gen_cfg.is_empty() {
                payload.as_object_mut().map(|o| o.remove("generationConfig"));
            } else {
                payload["generationConfig"] = Value::Object(gen_cfg);
            }
            let retry_resp = http_client()
                .post(&url)
                .header("Content-Type", "application/json")
                .header("x-goog-api-key", api_key)
                .timeout(timeout)
                .json(&payload)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            status = retry_resp.status();
            data = retry_resp.json().await.unwrap_or_else(|_| json!({}));
        }
    }

    if !status.is_success() {
        let msg = data
            .pointer("/error/message")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| format!("Gemini API request failed (HTTP {})", status.as_u16()));
        return Err(msg);
    }

    let text = data
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .map(|arr| {
            let answer = arr
                .iter()
                .filter(|p| !p.get("thought").and_then(Value::as_bool).unwrap_or(false))
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("")
                .trim()
                .to_string();
            if !answer.is_empty() {
                answer
            } else {
                arr.iter()
                    .filter_map(|p| p.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("")
                    .trim()
                    .to_string()
            }
        })
        .unwrap_or_default();

    if text.is_empty() {
        return Err("Empty response received from AI model".to_string());
    }
    Ok(text)
}

pub async fn generate_json_with_fallback(
    api_key: &str,
    parts: Vec<Value>,
    config: &GeminiCallConfig,
) -> Result<(String, String), ApiError> {
    let chain = gemini_model_chain();
    let mut attempted = Vec::new();
    let mut last_err = String::from("Unknown error");

    for model in &chain {
        attempted.push(model.clone());
        match call_gemini(api_key, model, parts.clone(), config).await {
            Ok(text) => return Ok((text, model.clone())),
            Err(err) => {
                last_err = err;
                if is_auth_error(&last_err) {
                    break;
                }
            }
        }
    }

    if is_auth_error(&last_err) {
        return Err(ApiError::model_chain(
            "Gemini rejected the API key. Check the key in Settings or on the server.",
        ));
    }
    Err(ApiError::model_chain(format!(
        "All Gemini models failed (tried: {}). Last error: {last_err}",
        attempted.join(", ")
    )))
}

fn parse_model_json(text: &str) -> Result<Value, ApiError> {
    let cleaned = text
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    if let Ok(v) = serde_json::from_str::<Value>(cleaned) {
        return Ok(v);
    }
    if let (Some(start), Some(end)) = (cleaned.find('{'), cleaned.rfind('}')) {
        if end > start {
            if let Ok(v) = serde_json::from_str::<Value>(&cleaned[start..=end]) {
                return Ok(v);
            }
        }
    }
    Err(ApiError::model_chain("AI returned malformed JSON"))
}

pub async fn analyze_page_handler(body: &Value, api_key: &str) -> Result<AiHandlerResult, ApiError> {
    let image_data = body
        .get("imageData")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::invalid_payload("Missing imageData in request body"))?;
    let page_number = body.get("pageNumber").and_then(Value::as_i64).unwrap_or(1);
    let total_pages = body.get("totalPages").and_then(Value::as_i64).unwrap_or(1);
    let column_layout = body
        .get("columnLayout")
        .and_then(Value::as_str)
        .unwrap_or("auto");
    let page_text_line = body
        .get("pageText")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(|t| {
            let frag: String = t.chars().take(1000).collect();
            format!("- Extracted Text Fragment: \"{frag}...\"")
        })
        .unwrap_or_default();

    let prompt = format!(
        "You are a world-class Document AI specialized in analyzing examination papers, academic worksheets, assignments, problem sets, and test questionnaires (printed, scanned, handwritten, or digital).\n\nPAGE CONTEXT:\n- Page Number: {page_number} of {total_pages}\n- Detected Layout Hint: {column_layout}\n{page_text_line}\n\nCRITICAL EXTRACTION DIRECTIVES:\n1. DETECT EVERY NUMBERED QUESTION INDIVIDUALLY (MANDATORY):\n   - Every single numbered item (e.g., \"1.\", \"2.\", \"3.\", \"4.\", \"5.\", \"6.\", \"Q1\", \"Q2\", \"Question 1\", \"Problem 1\", \"(1)\", \"(2)\") MUST be an independent, separate question entry in the questions array.\n   - STRICT PROHIBITION: DO NOT GROUP multiple questions together (e.g., NEVER combine questions 1, 2, 3 into a single box). Each numbered problem must have its own discrete bounding box.\n   - Question 1 begins at \"1.\" and ends immediately before \"2.\" begins. Question 2 begins at \"2.\" and ends immediately before \"3.\" begins, etc.\n   - If Question 3 has sub-parts like (a), (b), (c) with formulas or equations, include all sub-parts inside Question 3's bounding box until Question 4 starts.\n\n2. STRICT HEADER & FOOTER EXCLUSIONS (DO NOT INCLUDE IN BOUNDING BOXES):\n   - STRICTLY EXCLUDE university names, institution headers, department banners, paper names, paper codes, semester info, module titles, assignment titles, and faculty names.\n   - Question 1's top edge (ymin) MUST start right at the \"1.\" text line — NEVER at the top of the document or inside the university header.\n   - Ignore page numbers, scanner borders, and watermarks.\n\n3. ACCURATE BOUNDING BOX [ymin, xmin, ymax, xmax] (0 to 1000 normalized integer scale):\n   - Tight yet complete: Include the question number, prompt text, mathematical formulas, fractions, radicals, limits, summation symbols, tables, and diagrams belonging to that specific question.\n\n4. QUALITY & CONFIDENCE:\n   - Provide confidence score (0.0 to 1.0) and title_summary containing the opening line/summary of that specific question.\n\nReturn a structured JSON object."
    );

    let schema = json!({
        "type": "OBJECT",
        "properties": {
            "page_number": { "type": "INTEGER" },
            "detected_layout": { "type": "STRING" },
            "questions": {
                "type": "ARRAY",
                "items": {
                    "type": "OBJECT",
                    "properties": {
                        "question_number_raw": { "type": "STRING" },
                        "normalized_index": { "type": "INTEGER" },
                        "title_summary": { "type": "STRING" },
                        "box_2d": { "type": "ARRAY", "items": { "type": "INTEGER" } },
                        "has_diagram": { "type": "BOOLEAN" },
                        "diagram_types": { "type": "ARRAY", "items": { "type": "STRING" } },
                        "confidence": { "type": "NUMBER" },
                        "sub_parts_detected": { "type": "ARRAY", "items": { "type": "STRING" } },
                        "is_continuation_from_previous_page": { "type": "BOOLEAN" },
                        "continues_to_next_page": { "type": "BOOLEAN" },
                        "warnings": { "type": "ARRAY", "items": { "type": "STRING" } }
                    },
                    "required": ["question_number_raw", "title_summary", "box_2d", "has_diagram", "confidence"]
                }
            },
            "page_warnings": { "type": "ARRAY", "items": { "type": "STRING" } },
            "page_quality_score": { "type": "NUMBER" }
        },
        "required": ["page_number", "questions"]
    });

    let parts = vec![
        json!({ "inlineData": { "mimeType": "image/jpeg", "data": clean_base64(image_data) } }),
        json!({ "text": prompt }),
    ];
    let (text, model_used) = generate_json_with_fallback(
        api_key,
        parts,
        &GeminiCallConfig {
            response_mime_type: Some("application/json"),
            response_schema: Some(schema),
            ..Default::default()
        },
    )
    .await?;

    Ok(AiHandlerResult {
        json: parse_model_json(&text)?,
        model_used: Some(model_used),
    })
}

pub async fn validate_crop_handler(body: &Value, api_key: &str) -> Result<AiHandlerResult, ApiError> {
    let cropped = body
        .get("croppedImageData")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::invalid_payload("Missing croppedImageData"))?;
    let label = body
        .get("questionLabel")
        .and_then(Value::as_str)
        .unwrap_or("Unknown");

    let prompt = format!(
        "Validate the quality of this cropped question image (Expected question: \"{label}\").\nCheck:\n1. Is the question title/number clearly visible and complete?\n2. Is any text truncated or clipped at the top, bottom, left, or right edges?\n3. Are all diagrams, formulas, or tables fully enclosed without being cut in half?\n4. Does this crop contain only this question (no accidental overlapping fragments of next question)?\n5. Is readability clear?\n\nReturn structured JSON."
    );

    let schema = json!({
        "type": "OBJECT",
        "properties": {
            "is_valid": { "type": "BOOLEAN" },
            "is_text_truncated": { "type": "BOOLEAN" },
            "is_question_number_visible": { "type": "BOOLEAN" },
            "is_diagram_intact": { "type": "BOOLEAN" },
            "is_single_question_only": { "type": "BOOLEAN" },
            "readability_score": { "type": "NUMBER" },
            "suggestions": { "type": "ARRAY", "items": { "type": "STRING" } }
        },
        "required": [
            "is_valid",
            "is_text_truncated",
            "is_question_number_visible",
            "is_diagram_intact",
            "is_single_question_only",
            "readability_score"
        ]
    });

    let parts = vec![
        json!({ "inlineData": { "mimeType": "image/png", "data": clean_base64(cropped) } }),
        json!({ "text": prompt }),
    ];
    let (text, model_used) = generate_json_with_fallback(
        api_key,
        parts,
        &GeminiCallConfig {
            response_mime_type: Some("application/json"),
            response_schema: Some(schema),
            ..Default::default()
        },
    )
    .await?;

    Ok(AiHandlerResult {
        json: parse_model_json(&text)?,
        model_used: Some(model_used),
    })
}

pub async fn map_book_chapters_handler(
    body: &Value,
    api_key: &str,
) -> Result<AiHandlerResult, ApiError> {
    let total_pages = body
        .get("totalPages")
        .and_then(Value::as_i64)
        .filter(|&p| p >= 1)
        .ok_or_else(|| ApiError::invalid_payload("Missing or invalid totalPages"))?;

    let book_title_hint = body
        .get("bookTitleHint")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("Engineering / Academic Textbook");
    let user_instruction = body
        .get("userInstruction")
        .and_then(Value::as_str)
        .unwrap_or("");
    let toc_text: String = body
        .get("tocText")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .take(15_000)
        .collect();

    let candidate_json = body
        .get("candidateChapters")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .map(|a| {
            let slice: Vec<_> = a.iter().take(200).cloned().collect();
            serde_json::to_string_pretty(&slice).unwrap_or_default()
        })
        .unwrap_or_default();

    let offsets_json = body
        .get("firstPageOffsets")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .map(|a| serde_json::to_string_pretty(a).unwrap_or_default())
        .unwrap_or_default();

    let mut prompt = format!(
        "You are a world-class Document AI and Book Structural Analysis specialist.\nYour task is to analyze the Table of Contents, headings, and structural markers of this long-form book PDF and segregate it into all of its constituent chapters / units with exact physical PDF page boundaries.\n\nDOCUMENT DETAILS:\n- Total Physical PDF Pages: {total_pages}\n- Detected/Hinted Book Title: \"{book_title_hint}\"\n"
    );
    if !user_instruction.is_empty() {
        prompt.push_str(&format!("- User Note/Instruction: \"{user_instruction}\"\n"));
    }
    if !toc_text.is_empty() {
        prompt.push_str(&format!(
            "\nEXTRACTED TABLE OF CONTENTS & EARLY PAGES TEXT:\n\"\"\"\n{toc_text}\n\"\"\"\n"
        ));
    }
    if !candidate_json.is_empty() {
        prompt.push_str(&format!(
            "\nDISCOVERED CANDIDATE HEADING SIGNALS:\n{candidate_json}\n"
        ));
    }
    if !offsets_json.is_empty() {
        prompt.push_str(&format!(
            "\nDETECTED PRINTED-TO-PHYSICAL PAGE SAMPLES:\n{offsets_json}\n"
        ));
    }
    prompt.push_str(&format!(
        "\nCRITICAL REQUIREMENTS:\n1. DETECT EVERY CHAPTER / UNIT IN FULL sequentially.\n2. Calibrate printed page numbers to physical PDF pages.\n3. Strict zero-gap physical pagination ending at {total_pages}.\nReturn valid JSON."
    ));

    let mut parts = Vec::new();
    if let Some(toc_img) = body.get("tocImageData").and_then(Value::as_str) {
        if !toc_img.is_empty() {
            parts.push(json!({
                "inlineData": { "mimeType": "image/jpeg", "data": clean_base64(toc_img) }
            }));
        }
    }
    if let Some(toc_imgs) = body.get("tocImages").and_then(Value::as_array) {
        for item in toc_imgs.iter().take(15) {
            let b64 = item
                .as_str()
                .map(clean_base64)
                .or_else(|| item.get("data").and_then(Value::as_str).map(str::to_string));
            if let Some(data) = b64.filter(|s| !s.is_empty()) {
                parts.push(json!({
                    "inlineData": { "mimeType": "image/jpeg", "data": data }
                }));
            }
        }
    }
    parts.push(json!({ "text": prompt }));

    let schema = json!({
        "type": "OBJECT",
        "properties": {
            "book_title": { "type": "STRING" },
            "total_discovered_chapters": { "type": "INTEGER" },
            "chapters": {
                "type": "ARRAY",
                "items": {
                    "type": "OBJECT",
                    "properties": {
                        "chapter_index": { "type": "INTEGER" },
                        "chapter_title": { "type": "STRING" },
                        "start_page": { "type": "INTEGER" },
                        "end_page": { "type": "INTEGER" }
                    },
                    "required": ["chapter_index", "chapter_title", "start_page", "end_page"]
                }
            }
        },
        "required": ["book_title", "total_discovered_chapters", "chapters"]
    });

    let (text, model_used) = generate_json_with_fallback(
        api_key,
        parts,
        &GeminiCallConfig {
            response_mime_type: Some("application/json"),
            response_schema: Some(schema),
            ..Default::default()
        },
    )
    .await?;

    let mut parsed = parse_model_json(&text)?;
    if let Some(chapters) = parsed.get_mut("chapters").and_then(Value::as_array_mut) {
        if !chapters.is_empty() {
            chapters.sort_by_key(|c| c.get("start_page").and_then(Value::as_i64).unwrap_or(1));
            let first_start = chapters[0]
                .get("start_page")
                .and_then(Value::as_i64)
                .unwrap_or(1);
            let has_front = chapters
                .iter()
                .any(|c| c.get("start_page").and_then(Value::as_i64) == Some(1));
            if first_start > 1 && !has_front {
                chapters.insert(
                    0,
                    json!({
                        "chapter_index": 0,
                        "chapter_title": "Front Matter & Contents",
                        "start_page": 1,
                        "end_page": first_start - 1
                    }),
                );
            }
            let len = chapters.len();
            for i in 0..len {
                let end_page = if i + 1 < len {
                    chapters[i + 1]
                        .get("start_page")
                        .and_then(Value::as_i64)
                        .unwrap_or(total_pages)
                        - 1
                } else {
                    total_pages
                };
                chapters[i]["end_page"] = json!(end_page);
            }
            let starts_with_front = chapters[0]
                .get("start_page")
                .and_then(Value::as_i64)
                == Some(1)
                && chapters[0]
                    .get("chapter_title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_lowercase()
                    .contains("front");
            let mut seq = if starts_with_front { 0i64 } else { 1i64 };
            for ch in chapters.iter_mut() {
                ch["chapter_index"] = json!(seq);
                seq += 1;
            }
            let count = chapters.len();
            parsed["total_discovered_chapters"] = json!(count);
        }
    }

    Ok(AiHandlerResult {
        json: parsed,
        model_used: Some(model_used),
    })
}

pub async fn detect_chapter_title_handler(
    body: &Value,
    api_key: &str,
) -> Result<AiHandlerResult, ApiError> {
    let page_number = body
        .get("pageNumber")
        .and_then(Value::as_i64)
        .ok_or_else(|| ApiError::invalid_payload("Missing pageNumber in request body"))?;
    let chapter_suffix = body
        .get("chapterIndex")
        .and_then(Value::as_i64)
        .map(|c| format!(" (Chapter #{c})"))
        .unwrap_or_default();
    let page_text_line = body
        .get("pageText")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(|t| {
            let frag: String = t.chars().take(1500).collect();
            format!("Extracted Page Text Fragment: \"{frag}\"")
        })
        .unwrap_or_default();

    let mut parts = Vec::new();
    if let Some(img) = body.get("imageData").and_then(Value::as_str) {
        if !img.is_empty() {
            parts.push(json!({
                "inlineData": { "mimeType": "image/jpeg", "data": clean_base64(img) }
            }));
        }
    }
    let prompt = format!(
        "You are a specialized, high-speed book structural analyzer.\nAnalyze Page {page_number} of this book, which is designated as the STARTING / OPENING PAGE of a chapter or section{chapter_suffix}.\n{page_text_line}\n\nExtract the clean, formal chapter or unit title (under 80 characters) as JSON."
    );
    parts.push(json!({ "text": prompt }));

    let schema = json!({
        "type": "OBJECT",
        "properties": {
            "chapter_title": { "type": "STRING" },
            "is_chapter_opener": { "type": "BOOLEAN" },
            "confidence": { "type": "NUMBER" }
        },
        "required": ["chapter_title"]
    });

    let (text, model_used) = generate_json_with_fallback(
        api_key,
        parts,
        &GeminiCallConfig {
            response_mime_type: Some("application/json"),
            response_schema: Some(schema),
            ..Default::default()
        },
    )
    .await?;

    Ok(AiHandlerResult {
        json: parse_model_json(&text)?,
        model_used: Some(model_used),
    })
}

pub async fn transcribe_handwriting_handler(
    body: &Value,
    api_key: &str,
) -> Result<AiHandlerResult, ApiError> {
    static MIME_RE: OnceLock<Regex> = OnceLock::new();
    let mime_re =
        MIME_RE.get_or_init(|| Regex::new(r"^data:(image/(?:png|jpeg|webp));base64,").unwrap());

    let image_data = body
        .get("imageData")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::invalid_payload("Missing imageData in request body"))?;

    let mime_type = mime_re
        .captures(image_data)
        .and_then(|c| c.get(1).map(|m| m.as_str()))
        .unwrap_or("image/png");

    let prompt = "Transcribe the handwriting or glyph sheet in this image EXACTLY, character by character.\nRules:\n- Return one string per visual row of handwritten characters, top to bottom, in the exact order they appear.\n- Ignore printed section headers, category titles, and small printed cell guide labels — transcribe ONLY the target handwritten glyphs.\n- Preserve case, digits, punctuation, and single Unicode symbols.\n- Separate words or grid cells with a single space.";

    let schema = json!({
        "type": "OBJECT",
        "properties": {
            "lines": {
                "type": "ARRAY",
                "items": { "type": "STRING" }
            }
        },
        "required": ["lines"]
    });

    let parts = vec![
        json!({ "inlineData": { "mimeType": mime_type, "data": clean_base64(image_data) } }),
        json!({ "text": prompt }),
    ];

    let (text, model_used) = generate_json_with_fallback(
        api_key,
        parts,
        &GeminiCallConfig {
            response_mime_type: Some("application/json"),
            response_schema: Some(schema),
            temperature: Some(0.0),
            max_output_tokens: Some(4096),
            timeout_ms: Some(10_000),
            ..Default::default()
        },
    )
    .await?;

    let parsed = parse_model_json(&text)?;
    let lines: Vec<Value> = parsed
        .get("lines")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .take(80)
                .filter_map(|item| {
                    let raw = item
                        .as_str()
                        .or_else(|| item.get("text").and_then(Value::as_str))
                        .unwrap_or("");
                    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
                    if collapsed.is_empty() {
                        None
                    } else {
                        Some(json!({ "text": collapsed, "chars": [] }))
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(AiHandlerResult {
        json: json!({ "lines": lines }),
        model_used: Some(model_used),
    })
}

pub async fn validate_gemini_key_handler(api_key: &str) -> AiHandlerResult {
    let chain = gemini_model_chain();
    let mut attempted = Vec::new();
    let mut last_message = String::from("Unknown error");

    for model in &chain {
        attempted.push(model.clone());
        match call_gemini(
            api_key,
            model,
            vec![json!({ "text": "Reply with a single word: OK" })],
            &GeminiCallConfig::default(),
        )
        .await
        {
            Ok(reply) => {
                return AiHandlerResult {
                    json: json!({
                        "valid": true,
                        "model_used": model,
                        "models": chain,
                        "reply": reply,
                    }),
                    model_used: Some(model.clone()),
                };
            }
            Err(err) => {
                last_message = err;
                if is_auth_error(&last_message) {
                    break;
                }
            }
        }
    }

    let invalid_key = is_auth_error(&last_message);
    let error = if invalid_key {
        "Gemini rejected this API key. Double-check that you copied the full key and that it is enabled for the Gemini API.".to_string()
    } else {
        format!(
            "Could not reach Gemini (tried: {}). Last error: {last_message}",
            attempted.join(", ")
        )
    };
    AiHandlerResult {
        json: json!({
            "valid": false,
            "error": error,
            "models": chain,
        }),
        model_used: None,
    }
}

fn clamp_confidence(v: Option<&Value>) -> f64 {
    let n = v.and_then(Value::as_f64).unwrap_or(0.7);
    if !n.is_finite() {
        return 0.7;
    }
    let scaled = if n > 1.0 { n / 100.0 } else { n };
    scaled.clamp(0.0, 1.0)
}

pub async fn detect_orientation_handler(
    body: &Value,
    api_key: &str,
) -> Result<AiHandlerResult, ApiError> {
    let candidates: Vec<&str> = body
        .get("candidates")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    if candidates.len() == ORIENTATION_CANDIDATE_ANGLES.len() {
        let mut parts = vec![json!({
            "text": "You are an expert document vision analyzer. You will see 4 candidate rotations of the SAME document. Disregard device status bars, clocks, battery icons, or letterbox borders; judge solely by the inner document text lines and character shapes. Below are the 4 options:"
        })];
        for (idx, url) in candidates.iter().enumerate() {
            parts.push(json!({ "text": format!("Option {}:", idx + 1) }));
            parts.push(
                json!({ "inlineData": { "mimeType": "image/jpeg", "data": clean_base64(url) } }),
            );
        }
        parts.push(json!({
            "text": "Pick the option in which the document is upright (1=0°, 2=90° CW, 3=180° CW, 4=270° CW). Provide observations, uprightOption (1..4), rotationNeeded (0/90/180/270), confidence (0..1), isMirrored, and detectedTextSample."
        }));

        let schema = json!({
            "type": "OBJECT",
            "properties": {
                "observations": { "type": "STRING" },
                "uprightOption": { "type": "INTEGER" },
                "rotationNeeded": { "type": "INTEGER" },
                "confidence": { "type": "NUMBER" },
                "isMirrored": { "type": "BOOLEAN" },
                "detectedTextSample": { "type": "STRING" }
            },
            "required": ["observations", "uprightOption", "confidence"]
        });

        let (text, model_used) = generate_json_with_fallback(
            api_key,
            parts,
            &GeminiCallConfig {
                response_mime_type: Some("application/json"),
                response_schema: Some(schema),
                max_output_tokens: Some(ORIENTATION_MAX_OUTPUT_TOKENS),
                temperature: Some(0.0),
                ..Default::default()
            },
        )
        .await?;

        let parsed = parse_model_json(&text)?;
        let opt = parsed.get("uprightOption").and_then(Value::as_i64).unwrap_or(0);
        let rotation_needed = if (1..=4).contains(&opt) {
            ORIENTATION_CANDIDATE_ANGLES[(opt - 1) as usize]
        } else if let Some(rot) = parsed.get("rotationNeeded").and_then(Value::as_f64) {
            let norm = (((rot / 90.0).round() as i32 * 90).rem_euclid(360)) as u16;
            if ORIENTATION_CANDIDATE_ANGLES.contains(&norm) {
                norm
            } else {
                0
            }
        } else {
            return Err(ApiError::model_chain("AI returned an invalid uprightOption"));
        };

        let reason = if rotation_needed == 0 {
            "Document is already upright".to_string()
        } else {
            format!("AI detected the page needs a {rotation_needed}° clockwise turn to be upright")
        };

        return Ok(AiHandlerResult {
            json: json!({
                "rotationNeeded": rotation_needed,
                "isUpright": rotation_needed == 0,
                "isMirroredHorizontally": parsed.get("isMirrored").and_then(Value::as_bool).unwrap_or(false),
                "confidence": clamp_confidence(parsed.get("confidence")),
                "detectedTextSample": parsed.get("detectedTextSample").and_then(Value::as_str).unwrap_or(""),
                "reason": reason,
                "observations": parsed.get("observations").and_then(Value::as_str).unwrap_or(""),
                "mode": "candidates",
            }),
            model_used: Some(model_used),
        });
    }

    let image_data = body
        .get("imageData")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::invalid_payload("Missing imageData or candidates in request body"))?;

    let schema = json!({
        "type": "OBJECT",
        "properties": {
            "observations": { "type": "STRING" },
            "textTopEdge": { "type": "STRING", "enum": ["top", "right", "bottom", "left"] },
            "rotationNeeded": { "type": "INTEGER" },
            "confidence": { "type": "NUMBER" },
            "isMirrored": { "type": "BOOLEAN" },
            "detectedTextSample": { "type": "STRING" }
        },
        "required": ["observations", "textTopEdge", "confidence"]
    });

    let parts = vec![
        json!({ "inlineData": { "mimeType": "image/jpeg", "data": clean_base64(image_data) } }),
        json!({ "text": "Examine this document image (ignoring outer phone status bars). Determine which edge of the image the TOP of the document text points towards: top (0°), right (270°), bottom (180°), or left (90°). Return JSON." }),
    ];

    let (text, model_used) = generate_json_with_fallback(
        api_key,
        parts,
        &GeminiCallConfig {
            response_mime_type: Some("application/json"),
            response_schema: Some(schema),
            max_output_tokens: Some(ORIENTATION_MAX_OUTPUT_TOKENS),
            temperature: Some(0.0),
            ..Default::default()
        },
    )
    .await?;

    let parsed = parse_model_json(&text)?;
    let edge = parsed
        .get("textTopEdge")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let rotation_needed = match edge.as_str() {
        "top" => 0,
        "right" => 270,
        "bottom" => 180,
        "left" => 90,
        _ => {
            if let Some(rot) = parsed.get("rotationNeeded").and_then(Value::as_f64) {
                (((rot / 90.0).round() as i32 * 90).rem_euclid(360)) as u16
            } else {
                return Err(ApiError::model_chain("AI returned an invalid textTopEdge"));
            }
        }
    };

    let reason = if rotation_needed == 0 {
        "Document is already upright".to_string()
    } else {
        format!("AI detected the page needs a {rotation_needed}° clockwise turn to be upright")
    };

    Ok(AiHandlerResult {
        json: json!({
            "rotationNeeded": rotation_needed,
            "isUpright": rotation_needed == 0,
            "isMirroredHorizontally": parsed.get("isMirrored").and_then(Value::as_bool).unwrap_or(false),
            "confidence": clamp_confidence(parsed.get("confidence")),
            "detectedTextSample": parsed.get("detectedTextSample").and_then(Value::as_str).unwrap_or(""),
            "reason": reason,
            "observations": parsed.get("observations").and_then(Value::as_str).unwrap_or(""),
            "mode": "single",
        }),
        model_used: Some(model_used),
    })
}
