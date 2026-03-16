# LLMConsole - Interactive Terminal UI for Managing Local LLMs

`llmconsole` is a Rust terminal UI for searching, installing, running, inspecting, and removing local Ollama models.

## Current support

- Search a curated Ollama catalog
- Install models with live progress
- Run installed Ollama models
- Remove installed Ollama models
- Check runtime availability from inside the app

## Requirements

- [Ollama](https://ollama.com/download)
- Rust + Cargo only if running from source

If Ollama is missing or not running, the app still opens and shows setup guidance in `System Check` and runtime-help dialogs.

## Easy run guide

### For normal users

1. Open the latest GitHub Release
2. Download the file for your OS
3. Extract it
4. Install Ollama: [https://ollama.com/download](https://ollama.com/download)
5. Start Ollama
6. Run `llmconsole`

Release targets:

- macOS
- Linux
- Windows

### macOS

1. Download the macOS release archive
2. Extract it
3. Install Ollama
4. Start Ollama:

```bash
ollama serve
```

5. Run:

```bash
./llmconsole
```

If macOS shows a warning like:

- `Apple could not verify "llmconsole" is free of malware`

then:

1. Try opening `llmconsole`
2. Open `System Settings` -> `Privacy & Security`
3. Scroll down to the security section
4. Click `Open Anyway`

You can also right-click the app or binary in Finder and choose `Open`.

### Linux

1. Download the Linux release archive
2. Extract it
3. Install Ollama
4. Start Ollama:

```bash
ollama serve
```

5. Run:

```bash
./llmconsole
```

If Linux says the file is not executable, run:

```bash
chmod +x ./llmconsole
./llmconsole
```

### Windows

1. Download the Windows release archive
2. Extract it
3. Install Ollama
4. Start Ollama in PowerShell:

```powershell
ollama serve
```

5. Run `llmconsole.exe`

Windows may show a Microsoft Defender SmartScreen warning for an unknown app. If that happens, users can review the warning and choose `More info` -> `Run anyway` only if they trust the downloaded release.

### For developers

If you want to run from source:

```bash
git clone https://github.com/sajjadrahat/llmconsole.git
cd llmconsole
cargo run
```

If you want to build a local release binary from source:

```bash
git clone https://github.com/sajjadrahat/llmconsole.git
cd llmconsole
cargo build --release
```

Built binary paths:

- macOS / Linux: `target/release/llmconsole`
- Windows: `target\\release\\llmconsole.exe`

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

## Remove LLMConsole

### If installed from a GitHub Release

- Delete the extracted `llmconsole` file
- Delete the extracted folder if you no longer need it

### If built from source

- Delete the cloned project folder
- or at minimum delete the built binary:
  - macOS / Linux: `target/release/llmconsole`
  - Windows: `target\\release\\llmconsole.exe`

### If installed with Cargo

```bash
cargo uninstall llmconsole
```

### Optional: stop Ollama too

If you also want to stop the Ollama background service:

- close it from the app exit dialog
- or stop it manually with:

```bash
pkill ollama
```

## Supported targets

- macOS
- Linux
- Windows

## Open source

This project uses the MIT license:

- [LICENSE](LICENSE)

Contribution files:

- [CONTRIBUTING.md](CONTRIBUTING.md)
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

## For maintainers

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

## Platform notes

- macOS may block unsigned apps with Gatekeeper until the user chooses `Open Anyway`
- Windows may show a SmartScreen reputation warning for a new unsigned binary
- Linux usually does not show the same kind of malware dialog, but downloaded binaries may need the executable bit set before they can run
