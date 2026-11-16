use pdf_studio_api::build_api_router;
use vercel_runtime::axum::VercelLayer;
use vercel_runtime::Error;

#[tokio::main]
async fn main() -> Result<(), Error> {
    let app = tower::ServiceBuilder::new()
        .layer(VercelLayer::new())
        .service(build_api_router());
    vercel_runtime::run(app).await
}
