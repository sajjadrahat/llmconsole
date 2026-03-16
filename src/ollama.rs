use anyhow::{Context, Result};
use reqwest::Client;
use serde::Deserialize;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    sync::mpsc::UnboundedSender,
};
use std::process::Stdio;

#[derive(Debug, Clone)]
pub struct InstalledModel {
    pub name: String,
    pub size: String,
    pub status: String,
}

#[derive(Debug, Deserialize)]
struct TagsResponse {
    models: Option<Vec<OllamaModel>>,
}

#[derive(Debug, Deserialize)]
struct OllamaModel {
    name: String,
    size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct GenerateResponse {
    response: String,
}

#[derive(Clone)]
pub struct OllamaClient {
    http: Client,
    base_url: String,
}

#[derive(Debug, Clone)]
pub struct PullProgress {
    pub line: String,
}

impl OllamaClient {
    pub fn new() -> Self {
        Self {
            http: Client::new(),
            base_url: "http://127.0.0.1:11434".to_string(),
        }
    }

    pub async fn health(&self) -> Result<String> {
        let payload = self.tags().await?;
        let count = payload.models.unwrap_or_default().len();
        Ok(format!("{count} model(s) available"))
    }

    pub async fn list_installed(&self) -> Result<Vec<InstalledModel>> {
        let payload = self.tags().await?;
        let models = payload.models.unwrap_or_default();
        Ok(models
            .into_iter()
            .map(|model| InstalledModel {
                name: model.name,
                size: format_size(model.size.unwrap_or(0)),
                status: "Ready".to_string(),
            })
            .collect())
    }

    pub async fn delete(&self, model_name: &str) -> Result<()> {
        self.http
            .delete(format!("{}/api/delete", self.base_url))
            .json(&serde_json::json!({ "name": model_name }))
            .send()
            .await
            .context("Failed to reach Ollama delete endpoint")?
            .error_for_status()
            .context("Ollama rejected delete request")?;
        Ok(())
    }

    pub async fn stop_service(&self) -> Result<()> {
        let status = if cfg!(target_os = "windows") {
            Command::new("taskkill")
                .args(["/IM", "ollama.exe", "/F"])
                .status()
                .await
                .context("Failed to run taskkill for Ollama")?
        } else {
            Command::new("pkill")
                .arg("ollama")
                .status()
                .await
                .context("Failed to run pkill for Ollama")?
        };

        if status.success() {
            Ok(())
        } else {
            anyhow::bail!("Could not stop Ollama")
        }
    }

    pub async fn generate(&self, model_name: &str, prompt: &str) -> Result<String> {
        let response = self
            .http
            .post(format!("{}/api/generate", self.base_url))
            .json(&serde_json::json!({
                "model": model_name,
                "prompt": prompt,
                "stream": false
            }))
            .send()
            .await
            .context("Failed to reach Ollama generate endpoint")?
            .error_for_status()
            .context("Ollama rejected generate request")?
            .json::<GenerateResponse>()
            .await
            .context("Failed to decode Ollama generate response")?;

        Ok(response.response.trim().to_string())
    }

    pub async fn pull_with_progress(
        &self,
        model_name: &str,
        progress_tx: UnboundedSender<PullProgress>,
    ) -> Result<()> {
        let mut child = Command::new("ollama")
            .kill_on_drop(true)
            .arg("pull")
            .arg(model_name)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Failed to start ollama pull")?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let mut tasks = Vec::new();

        if let Some(stdout) = stdout {
            let tx = progress_tx.clone();
            tasks.push(tokio::spawn(async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let cleaned = line.trim().to_string();
                    if !cleaned.is_empty() {
                        let _ = tx.send(PullProgress { line: cleaned });
                    }
                }
            }));
        }

        if let Some(stderr) = stderr {
            let tx = progress_tx.clone();
            tasks.push(tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let cleaned = line.trim().to_string();
                    if !cleaned.is_empty() {
                        let _ = tx.send(PullProgress { line: cleaned });
                    }
                }
            }));
        }

        let status = child.wait().await.context("Failed to wait for ollama pull")?;

        for task in tasks {
            let _ = task.await;
        }

        if status.success() {
            Ok(())
        } else {
            anyhow::bail!("ollama pull failed")
        }
    }

    async fn tags(&self) -> Result<TagsResponse> {
        self.http
            .get(format!("{}/api/tags", self.base_url))
            .send()
            .await
            .context("Failed to reach Ollama API")?
            .error_for_status()
            .context("Ollama returned an error")?
            .json::<TagsResponse>()
            .await
            .context("Failed to decode Ollama response")
    }
}

fn format_size(size_bytes: u64) -> String {
    if size_bytes == 0 {
        return "-".to_string();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut value = size_bytes as f64;
    let mut idx = 0usize;
    while value >= 1024.0 && idx < units.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    format!("{value:.1} {}", units[idx])
}
