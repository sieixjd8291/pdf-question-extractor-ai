#[tokio::main]
async fn main() -> Result<(), vercel_runtime::Error> {
    pdf_studio_vercel::run_vercel_router().await
}
