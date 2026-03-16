# LLMConsole - Interactive Terminal UI for Managing Local LLMs

`llmconsole` is a Rust terminal UI for searching, installing, running, inspecting, and removing local Ollama models.

## Current support

- Search a curated Ollama catalog
- Install models with live progress
- Run installed Ollama models
- Remove installed Ollama models
- Check runtime availability from inside the app

## Install for users

The easiest path for normal users is:

1. Open the latest GitHub Release
2. Download the archive for their OS
3. Extract it
4. Run `llmconsole`

Release targets:

- macOS
- Linux
- Windows

If users want to run from source instead, they can still use Cargo.

## What users need installed

`llmconsole` is the UI. Ollama is the runtime.

Users need:

- Rust + Cargo only if running from Git/source
- [Ollama](https://ollama.com/) installed

If Ollama is missing or not running, the app still opens and shows setup guidance in `System Check` and runtime-help dialogs.

## Background processes and memory

- `llmconsole` itself is lightweight and exits fully when the app closes
- Ollama is a separate service
- If the user starts `ollama serve`, it stays running until they stop it
- Pressing `Esc` opens an exit dialog when Ollama is available
- From that dialog, the user can choose:
  - close only `LLMConsole`
  - close `LLMConsole` and stop Ollama

That is intentional: Ollama may also be serving other tools at the same time.

To stop Ollama manually:

```bash
pkill ollama
```

or stop the terminal/process where `ollama serve` is running.

## Supported targets

- macOS
- Linux
- Windows

## Run from Git

```bash
cd "/Users/srahat/Desktop/MLDE/Emerging Technologies/llmconsole"
cargo run
```

## Build a local binary

```bash
cd "/Users/srahat/Desktop/MLDE/Emerging Technologies/llmconsole"
cargo install --path .
llmconsole
```

## GitHub Releases

This repo is set up for release builds through GitHub Actions.

When you push a tag like:

```bash
git tag v0.1.0
git push origin v0.1.0
```

GitHub Actions will build release archives for:

- macOS Apple Silicon
- Linux x86_64
- Windows x86_64

and attach them to the GitHub Release automatically.

## Ollama setup

Install Ollama from:

- [Ollama Download](https://ollama.com/download)

### macOS

- Download Ollama from the official download page
- Move it to `Applications`
- Open it once
- If needed, run:

```bash
ollama serve
```

### Windows

- Download `OllamaSetup.exe` from the official download page
- Run the installer
- Open Ollama from the Start menu
- If needed, run:

```powershell
ollama serve
```

### Linux

- Install with:

```bash
curl -fsSL https://ollama.com/install.sh | sh
```

- Start it when needed:

```bash
ollama serve
```

Ollama is required for:

- installed model listing
- model installs
- model runs
- model removal

## Typical flow

1. Start Ollama:

```bash
ollama serve
```

2. Open `LLMConsole`
3. Go to `Search Models`
4. Pick a model and install it
5. Go to `Run Model`
6. Enter a prompt and run it

If Ollama is missing or not running, `LLMConsole` shows a popup with install or start instructions for the current OS.

## Recommended starter models

- `phi3:mini`
- `qwen2.5:3b`
- `qwen2.5:7b`
- `deepseek-r1:1.5b`
- `mistral:7b`

## Stack

- Rust
- ratatui
- crossterm
- tokio
- reqwest
- serde
- directories
