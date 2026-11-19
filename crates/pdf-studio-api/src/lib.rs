pub mod ai_handlers;
pub mod latex_handler;
pub mod latex_repair_handler;

use ai_handlers::{
    analyze_page_handler, detect_chapter_title_handler, detect_orientation_handler,
    gemini_model_chain, map_book_chapters_handler, resolve_api_key, transcribe_handwriting_handler,
    validate_crop_handler, validate_gemini_key_handler, AiHandlerResult, ApiError,
};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Multipart};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::{Json, Router};
use base64::Engine as _;
use latex_handler::compile_latex;
use latex_repair_handler::automatically_repair_latex;
use pdf_studio_core::latex_repair::LatexContextFile;
use pdf_studio_orient::{analyze_and_correct_buffer_orientation, OrientationEngineOptions};
use serde_json::{json, Value};

fn extract_request_key(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-gemini-api-key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn resolve_key_from_headers(headers: &HeaderMap) -> Result<String, ApiError> {
    let req_key = extract_request_key(headers);
    let env_key = std::env::var("GEMINI_API_KEY").ok();
    resolve_api_key(req_key.as_deref(), env_key.as_deref())
}

fn ai_response(result: Result<AiHandlerResult, ApiError>) -> Response {
    match result {
        Ok(ok) => {
            let mut resp = Json(ok.json).into_response();
            if let Some(model) = ok.model_used {
                if let Ok(hv) = HeaderValue::from_str(&model) {
                    resp.headers_mut().insert("X-Gemini-Model-Used", hv);
                }
            }
            resp
        }
        Err(err) => {
            let code = StatusCode::from_u16(err.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            (code, Json(json!({ "error": err.message }))).into_response()
        }
    }
}

async fn health_route() -> Json<Value> {
    let has_key = std::env::var("GEMINI_API_KEY")
        .ok()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    Json(json!({
        "status": "ok",
        "runtime": "rust",
        "hasApiKey": has_key,
        "models": gemini_model_chain(),
        "timestamp": chrono::Utc::now().to_rfc3339(),
    }))
}

async fn analyze_page_route(headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let key = match resolve_key_from_headers(&headers) {
        Ok(k) => k,
        Err(e) => return ai_response(Err(e)),
    };
    ai_response(analyze_page_handler(&body, &key).await)
}

async fn detect_orientation_route(headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let key = match resolve_key_from_headers(&headers) {
        Ok(k) => k,
        Err(e) => return ai_response(Err(e)),
    };
    ai_response(detect_orientation_handler(&body, &key).await)
}

async fn validate_crop_route(headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let key = match resolve_key_from_headers(&headers) {
        Ok(k) => k,
        Err(e) => return ai_response(Err(e)),
    };
    ai_response(validate_crop_handler(&body, &key).await)
}

async fn map_book_chapters_route(headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let key = match resolve_key_from_headers(&headers) {
        Ok(k) => k,
        Err(e) => return ai_response(Err(e)),
    };
    ai_response(map_book_chapters_handler(&body, &key).await)
}

async fn detect_chapter_title_route(headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let key = match resolve_key_from_headers(&headers) {
        Ok(k) => k,
        Err(e) => return ai_response(Err(e)),
    };
    ai_response(detect_chapter_title_handler(&body, &key).await)
}

async fn transcribe_handwriting_route(headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let key = match resolve_key_from_headers(&headers) {
        Ok(k) => k,
        Err(e) => return ai_response(Err(e)),
    };
    ai_response(transcribe_handwriting_handler(&body, &key).await)
}

async fn validate_gemini_key_route(headers: HeaderMap) -> Response {
    let Ok(key) = resolve_key_from_headers(&headers) else {
        return Json(json!({ "valid": false, "error": "No API key provided." })).into_response();
    };
    ai_response(Ok(validate_gemini_key_handler(&key).await))
}

async fn local_orient_route(headers: HeaderMap, body: Bytes) -> Response {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let mut image_bytes: Option<Vec<u8>> = None;
    let mut skip_rotated_buffer = false;

    if content_type.starts_with("multipart/form-data") {
        let req = axum::http::Request::builder()
            .header(header::CONTENT_TYPE, content_type)
            .body(axum::body::Body::from(body))
            .unwrap();
        if let Ok(mut mp) =
            <Multipart as axum::extract::FromRequest<()>>::from_request(req, &()).await
        {
            while let Ok(Some(field)) = mp.next_field().await {
                let name = field.name().unwrap_or("").to_string();
                if name == "image" {
                    if let Ok(b) = field.bytes().await {
                        image_bytes = Some(b.to_vec());
                    }
                } else if name == "rotatedBuffer" || name == "returnRotatedBuffer" {
                    if let Ok(t) = field.text().await {
                        if t.trim().eq_ignore_ascii_case("false") {
                            skip_rotated_buffer = true;
                        }
                    }
                }
            }
        }
    } else if let Ok(json_body) = serde_json::from_slice::<Value>(&body) {
        if let Some(b64) = json_body.get("imageBase64").and_then(Value::as_str) {
            let stripped = b64
                .split_once(";base64,")
                .map(|(_, d)| d)
                .unwrap_or(b64);
            if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(stripped.trim()) {
                image_bytes = Some(decoded);
            }
        }
        if json_body.get("rotatedBuffer") == Some(&Value::Bool(false))
            || json_body.get("rotatedBuffer").and_then(Value::as_str) == Some("false")
            || json_body.get("returnRotatedBuffer") == Some(&Value::Bool(false))
        {
            skip_rotated_buffer = true;
        }
    }

    let Some(buf) = image_bytes.filter(|b| !b.is_empty()) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "success": false,
                "error": "No image buffer provided. Send multipart form-data \"image\" or JSON \"imageBase64\"."
            })),
        )
            .into_response();
    };

    let opts = OrientationEngineOptions {
        return_rotated_buffer: !skip_rotated_buffer,
        ..Default::default()
    };

    let res = tokio::task::spawn_blocking(move || analyze_and_correct_buffer_orientation(&buf, &opts))
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r);

    match res {
        Ok(r) => {
            let corrected_b64 = r.corrected_buffer.as_ref().map(|b| {
                format!(
                    "data:image/jpeg;base64,{}",
                    base64::engine::general_purpose::STANDARD.encode(b)
                )
            });
            Json(json!({
                "success": true,
                "detectedRotation": r.detected_rotation,
                "confidence": r.confidence,
                "isSideways": r.is_sideways,
                "textAxis": r.text_axis,
                "periodicityRatio": r.periodicity_ratio,
                "horizontalPeriodicityScore": r.horizontal_periodicity_score,
                "verticalPeriodicityScore": r.vertical_periodicity_score,
                "ascenderPolarityScore": r.ascender_polarity_score,
                "roi": r.roi,
                "reason": r.reason,
                "votes": r.votes,
                "exifApplied": r.exif_applied,
                "inkCoverage": r.ink_coverage,
                "elapsedMs": r.elapsed_ms,
                "needsRotation": r.detected_rotation.as_u16() != 0,
                "correctedBase64": corrected_b64,
            }))
            .into_response()
        }
        Err(err_msg) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "success": false, "error": err_msg })),
        )
            .into_response(),
    }
}

async fn latex_compile_route(Json(body): Json<Value>) -> Response {
    let tex = body.get("tex").and_then(Value::as_str);
    let files: Vec<LatexContextFile> = body
        .get("files")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    let outcome = compile_latex(tex, &files).await;
    if let Some(pdf) = outcome.pdf {
        let mut resp = Response::new(axum::body::Body::from(pdf));
        resp.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/pdf"),
        );
        let eng = outcome.engine.as_deref().unwrap_or("tex");
        if let Ok(hv) = HeaderValue::from_str(eng) {
            resp.headers_mut().insert("X-LaTeX-Engine", hv);
        }
        if let Some(via) = outcome.via {
            if let Ok(hv) = HeaderValue::from_str(via) {
                resp.headers_mut().insert("X-LaTeX-Via", hv);
            }
        }
        resp
    } else if outcome.status_code == 204 {
        StatusCode::NO_CONTENT.into_response()
    } else {
        let code =
            StatusCode::from_u16(outcome.status_code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let payload = outcome
            .json
            .unwrap_or_else(|| json!({ "error": "LaTeX compilation failed." }));
        (code, Json(payload)).into_response()
    }
}

async fn latex_repair_route(headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let req_key = extract_request_key(&headers);
    let (status, json_body) = automatically_repair_latex(&body, req_key.as_deref()).await;
    let code = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut resp = (code, Json(json_body)).into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

async fn api_not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "error": "API route not found." })),
    )
        .into_response()
}

pub fn build_api_router() -> Router {
    Router::new()
        .route("/api/health", get(health_route))
        .route("/api/analyze-page", post(analyze_page_route))
        .route("/api/detect-orientation", post(detect_orientation_route))
        .route("/api/local-orient", post(local_orient_route))
        .route("/api/validate-crop", post(validate_crop_route))
        .route("/api/map-book-chapters", post(map_book_chapters_route))
        .route("/api/detect-chapter-title", post(detect_chapter_title_route))
        .route(
            "/api/transcribe-handwriting",
            post(transcribe_handwriting_route),
        )
        .route("/api/validate-gemini-key", post(validate_gemini_key_route))
        .route("/api/latex-compile", post(latex_compile_route))
        .route("/api/latex-repair", post(latex_repair_route))
        .route("/api/{*rest}", any(api_not_found))
        .layer(DefaultBodyLimit::max(2000 * 1024 * 1024))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[tokio::test]
    async fn axum_router_serves_health_and_json_404_and_local_orient() {
        let app = build_api_router();

        // 1. GET /api/health
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["status"], "ok");
        assert_eq!(v["runtime"], "rust");

        // 2. Unknown /api/unknown -> 404 JSON
        let res404 = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/does-not-exist")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res404.status(), StatusCode::NOT_FOUND);

        // 3. POST /api/local-orient without image -> 400 JSON
        let res400 = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/local-orient")
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res400.status(), StatusCode::BAD_REQUEST);
    }
}
