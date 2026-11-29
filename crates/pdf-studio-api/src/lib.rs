pub mod ai_handlers;
pub mod latex_handler;
pub mod latex_repair_handler;

use ai_handlers::{
    analyze_page_handler, detect_chapter_title_handler, gemini_model_chain, resolve_api_key,
    transcribe_handwriting_handler, AiHandlerResult, ApiError,
};
use axum::extract::DefaultBodyLimit;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::{Json, Router};
use latex_handler::compile_latex;
use latex_repair_handler::automatically_repair_latex;
use pdf_studio_core::latex_repair::LatexContextFile;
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

fn first_non_empty_env(keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        std::env::var(key)
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    })
}

async fn env_js_route() -> Response {
    let mut payload = serde_json::Map::new();
    if let Some(url) = first_non_empty_env(&[
        "VITE_SUPABASE_URL",
        "NEXT_PUBLIC_SUPABASE_URL",
        "SUPABASE_URL",
    ]) {
        payload.insert("VITE_SUPABASE_URL".to_string(), Value::String(url));
    }
    if let Some(anon) = first_non_empty_env(&[
        "VITE_SUPABASE_ANON_KEY",
        "NEXT_PUBLIC_SUPABASE_ANON_KEY",
        "SUPABASE_ANON_KEY",
    ]) {
        payload.insert("VITE_SUPABASE_ANON_KEY".to_string(), Value::String(anon));
    }
    let serialized = Value::Object(payload).to_string().replace('<', "\\u003c");
    let body = format!(
        "window.__PDF_STUDIO_ENV__=Object.assign({{}},window.__PDF_STUDIO_ENV__,{serialized});\n"
    );
    let mut resp = Response::new(axum::body::Body::from(body));
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/javascript; charset=utf-8"),
    );
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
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
        .route("/api/env.js", get(env_js_route))
        .route("/api/health", get(health_route))
        .route("/api/analyze-page", post(analyze_page_route))
        .route("/api/detect-chapter-title", post(detect_chapter_title_route))
        .route(
            "/api/transcribe-handwriting",
            post(transcribe_handwriting_route),
        )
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
    async fn axum_router_serves_health_and_json_404() {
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
            .oneshot(
                Request::builder()
                    .uri("/api/does-not-exist")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res404.status(), StatusCode::NOT_FOUND);
    }
}
