use axum::http::{HeaderValue, Request};
use axum::middleware::{self, Next};
use axum::response::Response;
use pdf_studio_api::build_api_router;
use vercel_runtime::axum::VercelLayer;
use vercel_runtime::Error;

async fn security_headers(req: Request<axum::body::Body>, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(
        "X-Content-Type-Options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        "Referrer-Policy",
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        "Strict-Transport-Security",
        HeaderValue::from_static("max-age=63072000"),
    );
    res
}

/// Runs the pure-Rust Axum API router inside Vercel's official Rust runtime.
pub async fn run_vercel_router() -> Result<(), Error> {
    let router = build_api_router().layer(middleware::from_fn(security_headers));
    let app = tower::ServiceBuilder::new()
        .layer(VercelLayer::new())
        .service(router);
    vercel_runtime::run(app).await
}
