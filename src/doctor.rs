use std::env;

use directories::ProjectDirs;
use std::path::PathBuf;
use which::which;

use crate::ollama::OllamaClient;

pub async fn system_lines() -> Vec<String> {
    let mut lines = Vec::new();
    let ollama_installed = which("ollama").is_ok();
    lines.push(format!("OS: {}", env::consts::OS));
    lines.push(format!("Arch: {}", env::consts::ARCH));
    lines.push(format!("App config dir: {}", config_dir().display()));
    lines.push("".to_string());
    lines.push("Ollama".to_string());
    lines.push(format!(
        "Ollama CLI: {}",
        if ollama_installed {
            "Found"
        } else {
            "Missing"
        }
    ));

    let client = OllamaClient::new();
    match client.health().await {
        Ok(message) => lines.push(format!("Ollama API: Reachable ({message})")),
        Err(error) => lines.push(format!("Ollama API: Unavailable ({error})")),
    }

    lines.push("".to_string());
    lines.push("Quick help".to_string());
    lines.extend(ollama_help_lines("install and run models"));

    lines
}

pub fn ollama_help_title() -> String {
    if which("ollama").is_ok() {
        "Start Ollama".to_string()
    } else {
        "Install Ollama".to_string()
    }
}

pub fn ollama_help_lines(action: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let installed = which("ollama").is_ok();

    if installed {
        lines.push(format!("Ollama is installed, but it is not running yet for {action}."));
        lines.push("".to_string());
        match env::consts::OS {
            "macos" => {
                lines.push("Start Ollama on macOS:".to_string());
                lines.push("1. Open the Ollama app from Applications".to_string());
                lines.push("2. Or run: ollama serve".to_string());
            }
            "windows" => {
                lines.push("Start Ollama on Windows:".to_string());
                lines.push("1. Open the Ollama app from the Start menu".to_string());
                lines.push("2. Or run: ollama serve".to_string());
            }
            _ => {
                lines.push("Start Ollama on Linux:".to_string());
                lines.push("1. Run: ollama serve".to_string());
                lines.push("2. Or if installed as a service: sudo systemctl start ollama".to_string());
            }
        }
        lines.push("".to_string());
        lines.push("Then return here and try again.".to_string());
        return lines;
    }

    lines.push(format!("Ollama is required to {action}."));
    lines.push("".to_string());
    match env::consts::OS {
        "macos" => {
            lines.push("Install Ollama on macOS:".to_string());
            lines.push("1. Download the app from https://ollama.com/download".to_string());
            lines.push("2. Move Ollama to Applications".to_string());
            lines.push("3. Open the app once so the CLI is added".to_string());
            lines.push("4. If needed, run: ollama serve".to_string());
        }
        "windows" => {
            lines.push("Install Ollama on Windows:".to_string());
            lines.push("1. Download OllamaSetup.exe from https://ollama.com/download".to_string());
            lines.push("2. Run the installer".to_string());
            lines.push("3. Open Ollama from the Start menu".to_string());
            lines.push("4. If needed, run: ollama serve".to_string());
        }
        _ => {
            lines.push("Install Ollama on Linux:".to_string());
            lines.push("1. Run: curl -fsSL https://ollama.com/install.sh | sh".to_string());
            lines.push("2. Start it with: ollama serve".to_string());
            lines.push("3. Or as a service: sudo systemctl start ollama".to_string());
        }
    }
    lines.push("".to_string());
    lines.push("After setup, come back and try again.".to_string());
    lines
}

fn config_dir() -> PathBuf {
    ProjectDirs::from("com", "srahat", "llmconsole")
        .map(|dirs| dirs.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}
