# Contributing to LLMConsole

Thanks for contributing to `LLMConsole`.

## Before you start

- Read the [README](README.md)
- Make sure Ollama is installed: [https://ollama.com/download](https://ollama.com/download)
- Make sure Rust is installed if you are building from source: [https://rustup.rs](https://rustup.rs)

## Local setup

```bash
git clone https://github.com/sajjadrahat/llmconsole.git
cd llmconsole
cargo build
cargo run
```

Start Ollama in another terminal when you want to test model install or run flows:

```bash
ollama serve
```

## Branch workflow

Please do not work directly on `main`.

Create a branch for each change:

```bash
git checkout -b fix/search-scroll
```

Good branch name examples:

- `fix/search-scroll`
- `fix/chat-autoscroll`
- `feat/release-packaging`
- `feat/run-screen-polish`
- `docs/readme-cleanup`

## Development workflow

1. Create a branch
2. Make a focused change
3. Build locally:

```bash
cargo build
```

4. Run locally:

```bash
cargo run
```

5. Commit with a clear message
6. Push your branch
7. Open a pull request

## Pull request expectations

Please keep pull requests focused and easy to review.

A good PR should include:

- what changed
- why it changed
- how it was tested
- screenshots or terminal captures if the UI changed

## Style notes

- Keep the UI simple and readable
- Prefer small, clear changes over broad rewrites
- Keep wording user-facing and practical
- Avoid machine-specific paths in docs

## Reporting bugs

When opening a bug report, include:

- OS
- how you installed `LLMConsole`
- whether Ollama was installed and running
- what you expected
- what actually happened
- screenshots if helpful

## Feature requests

Feature requests are welcome. Please explain:

- the problem
- the expected workflow
- why it would improve the app for real users
