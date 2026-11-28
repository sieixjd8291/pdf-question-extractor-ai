use axum::http::{HeaderValue, Request};
use axum::middleware::{self, Next};
use axum::response::Response;
use pdf_studio_api::build_api_router;
use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use tower_http::compression::CompressionLayer;
use tower_http::services::{ServeDir, ServeFile};

fn load_dotenv_files() {
    for filename in [".env.development.local", ".env.local", ".env"] {
        let Ok(content) = fs::read_to_string(filename) else {
            continue;
        };
        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let line = line.strip_prefix("export ").map(str::trim).unwrap_or(line);
            let Some((key_raw, val_raw)) = line.split_once('=') else {
                continue;
            };
            let key = key_raw.trim();
            if key.is_empty() || std::env::var_os(key).is_some() {
                continue;
            }
            let mut val = val_raw.trim().to_string();
            if (val.starts_with('"') && val.ends_with('"') && val.len() >= 2)
                || (val.starts_with('\'') && val.ends_with('\'') && val.len() >= 2)
            {
                val = val[1..val.len() - 1].to_string();
            }
            std::env::set_var(key, val);
        }
    }
}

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

fn main() {
    load_dotenv_files();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("failed to build Tokio runtime");

    runtime.block_on(async {
        let port: u16 = std::env::var("PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3000);

        let dist_dir = std::env::var("PDF_STUDIO_DIST")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("dist"));
        let index_file = dist_dir.join("index.html");

        let spa_service = ServeDir::new(&dist_dir).not_found_service(ServeFile::new(index_file));

        let app = build_api_router()
            .fallback_service(spa_service)
            .layer(CompressionLayer::new())
            .layer(middleware::from_fn(security_headers));

        let addr = SocketAddr::from(([0, 0, 0, 0], port));
        println!("PDF Studio pure-Rust server listening on http://{addr}");
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .expect("failed to bind TCP listener");
        axum::serve(listener, app)
            .await
            .expect("server exited with error");
    });
}
