mod app;
mod doctor;
mod ollama;

use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = app::App::new();
    app.run().await
}
