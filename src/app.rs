use std::{
    io::{self, Stdout},
    time::{Duration, Instant},
};

use anyhow::Result;
use chrono::Local;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Margin, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Gauge, List, ListItem, Paragraph, Row, Table, Wrap},
};
use tokio::task::JoinHandle;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use crate::{
    doctor::{ollama_help_lines, ollama_help_title, system_lines},
    ollama::{InstalledModel, OllamaClient, PullProgress},
};

const BG: Color = Color::Rgb(235, 235, 235);
const PANEL: Color = Color::Rgb(242, 242, 242);
const PANEL_ALT: Color = Color::Rgb(224, 224, 224);
const BORDER: Color = Color::Rgb(72, 72, 72);
const TEXT: Color = Color::Rgb(18, 18, 18);
const MUTED: Color = Color::Rgb(90, 90, 90);
const ACCENT: Color = Color::Rgb(196, 28, 28);
const ACTIVE_BG: Color = Color::Rgb(18, 18, 18);
const ACTIVE_FG: Color = Color::Rgb(245, 245, 245);
const SUCCESS: Color = Color::Rgb(28, 115, 54);
const WARN: Color = Color::Rgb(150, 95, 0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Home,
    Search,
    Installed,
    Run,
    Remove,
    Doctor,
    Settings,
}

impl Screen {
    fn all() -> &'static [(Screen, &'static str)] {
        &[
            (Screen::Home, "Home"),
            (Screen::Search, "Search Models"),
            (Screen::Installed, "Installed Models"),
            (Screen::Run, "Run Model"),
            (Screen::Remove, "Remove Model"),
            (Screen::Doctor, "System Check"),
            (Screen::Settings, "Settings"),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunFocus {
    Prompt,
    Models,
    Output,
}

#[derive(Clone, Copy)]
struct SearchModel {
    name: &'static str,
    provider: &'static str,
    size: &'static str,
    recommended_ram: &'static str,
    best_for: &'static str,
    notes: &'static str,
}

#[derive(Clone)]
struct SearchEntry {
    name: String,
    provider: String,
    size: String,
    recommended_ram: String,
    best_for: String,
    notes: String,
    installed: bool,
}

#[derive(Clone)]
struct RuntimeEntry {
    name: String,
    provider: String,
    size: String,
    status: String,
}

#[derive(Clone)]
struct RemoveEntry {
    name: String,
    provider: String,
    size: String,
}

#[derive(Clone)]
struct ChatTurn {
    prompt: String,
    response: String,
    model: String,
    timestamp: String,
}

const SEARCH_MODELS: &[SearchModel] = &[
    SearchModel { name: "phi3:mini", provider: "Ollama", size: "~2.2 GB", recommended_ram: "8 GB", best_for: "Fast local prompts", notes: "Good first model for quick responses and lower-end machines." },
    SearchModel { name: "phi3:3.8b", provider: "Ollama", size: "~2.3 GB", recommended_ram: "8 GB", best_for: "General assistant", notes: "Compact Phi model with stronger general chat quality than the mini variant." },
    SearchModel { name: "phi4:14b", provider: "Ollama", size: "~9.1 GB", recommended_ram: "24 GB", best_for: "Reasoning and writing", notes: "Much stronger Phi model for users who can afford a heavier local runtime." },
    SearchModel { name: "phi4-mini", provider: "Ollama", size: "~2.5 GB", recommended_ram: "8 GB", best_for: "Small modern assistant", notes: "Good compact model when you want a newer Phi family option without large memory cost." },
    SearchModel { name: "llama3.2:3b", provider: "Ollama", size: "~2.0 GB", recommended_ram: "8 GB", best_for: "General chat", notes: "Solid general-purpose small model for everyday local use." },
    SearchModel { name: "llama3.2:1b", provider: "Ollama", size: "~1.3 GB", recommended_ram: "8 GB", best_for: "Very small devices", notes: "Useful on smaller machines when fast startup matters more than answer quality." },
    SearchModel { name: "llama3.1:8b", provider: "Ollama", size: "~4.7 GB", recommended_ram: "16 GB", best_for: "Stronger reasoning", notes: "Better quality answers than smaller models, but needs more memory." },
    SearchModel { name: "llama3.1:70b", provider: "Ollama", size: "~43 GB", recommended_ram: "64 GB+", best_for: "Large-scale reasoning", notes: "Very large local model for users with serious hardware." },
    SearchModel { name: "llama3.3:70b", provider: "Ollama", size: "~43 GB", recommended_ram: "64 GB+", best_for: "Large assistant", notes: "High-end Llama family model for larger local systems." },
    SearchModel { name: "llama3.2-vision:11b", provider: "Ollama", size: "~7.8 GB", recommended_ram: "24 GB", best_for: "Vision and text", notes: "Useful when you want multimodal local interaction with images and text." },
    SearchModel { name: "qwen2.5:0.5b", provider: "Ollama", size: "~0.7 GB", recommended_ram: "8 GB", best_for: "Tiny local assistant", notes: "Good for low-resource laptops and quick experiments." },
    SearchModel { name: "qwen2.5:1.5b", provider: "Ollama", size: "~1.3 GB", recommended_ram: "8 GB", best_for: "Small multilingual chat", notes: "Lightweight Qwen model with decent multilingual performance." },
    SearchModel { name: "qwen2.5:3b", provider: "Ollama", size: "~2.0 GB", recommended_ram: "8 GB", best_for: "Balanced local chat", notes: "Nice step up in quality while still staying reasonably light." },
    SearchModel { name: "qwen2.5:7b", provider: "Ollama", size: "~4.4 GB", recommended_ram: "16 GB", best_for: "Multilingual work", notes: "Balanced instruct model with good multilingual and coding performance." },
    SearchModel { name: "qwen2.5:14b", provider: "Ollama", size: "~8.8 GB", recommended_ram: "24 GB", best_for: "Higher-quality general use", notes: "For users who want a stronger Qwen model and have more RAM available." },
    SearchModel { name: "qwen2.5:32b", provider: "Ollama", size: "~19 GB", recommended_ram: "48 GB+", best_for: "Advanced multilingual use", notes: "Large Qwen option for stronger quality on capable machines." },
    SearchModel { name: "qwen2.5-coder:1.5b", provider: "Ollama", size: "~1.3 GB", recommended_ram: "8 GB", best_for: "Light coding help", notes: "Small coding-focused model that is easier to run than larger coder variants." },
    SearchModel { name: "qwen2.5-coder:7b", provider: "Ollama", size: "~4.7 GB", recommended_ram: "16 GB", best_for: "Coding assistant", notes: "Strong local coding model for code generation, debugging, and explanations." },
    SearchModel { name: "qwen2.5-coder:14b", provider: "Ollama", size: "~8.9 GB", recommended_ram: "24 GB", best_for: "Stronger coding tasks", notes: "Better coding quality for users who can afford more memory." },
    SearchModel { name: "qwq:32b", provider: "Ollama", size: "~19 GB", recommended_ram: "48 GB+", best_for: "Reasoning-heavy prompts", notes: "Reasoning-focused Qwen-family model for higher-end systems." },
    SearchModel { name: "mistral:7b", provider: "Ollama", size: "~4.1 GB", recommended_ram: "16 GB", best_for: "Coding utility", notes: "Compact instruct model that works well for coding and technical prompts." },
    SearchModel { name: "mistral-nemo:12b", provider: "Ollama", size: "~7.1 GB", recommended_ram: "24 GB", best_for: "General assistant", notes: "Balanced mid-sized Mistral-family model for broad local use." },
    SearchModel { name: "ministral:8b", provider: "Ollama", size: "~4.8 GB", recommended_ram: "16 GB", best_for: "Compact assistant", notes: "Small Mistral-family option for everyday prompts." },
    SearchModel { name: "mixtral:8x7b", provider: "Ollama", size: "~26 GB", recommended_ram: "48 GB+", best_for: "Higher-end local inference", notes: "Large mixture-of-experts model for high-end local setups." },
    SearchModel { name: "gemma2:2b", provider: "Ollama", size: "~1.6 GB", recommended_ram: "8 GB", best_for: "Lightweight systems", notes: "Useful when you want something small and responsive on limited hardware." },
    SearchModel { name: "gemma2:9b", provider: "Ollama", size: "~5.4 GB", recommended_ram: "16 GB", best_for: "General assistant", notes: "A stronger Gemma option for more capable local machines." },
    SearchModel { name: "gemma3:4b", provider: "Ollama", size: "~3.3 GB", recommended_ram: "12 GB", best_for: "Modern general use", notes: "Balanced Gemma 3 variant for general prompts and everyday use." },
    SearchModel { name: "gemma3:12b", provider: "Ollama", size: "~8.1 GB", recommended_ram: "24 GB", best_for: "Higher-quality assistant", notes: "Larger Gemma 3 option for users who want stronger results." },
    SearchModel { name: "gemma3:27b", provider: "Ollama", size: "~17 GB", recommended_ram: "48 GB+", best_for: "Large local assistant", notes: "Heavier Gemma 3 model for larger local setups." },
    SearchModel { name: "deepseek-r1:1.5b", provider: "Ollama", size: "~1.1 GB", recommended_ram: "8 GB", best_for: "Compact reasoning", notes: "Small DeepSeek reasoning model for lightweight local experiments." },
    SearchModel { name: "deepseek-r1:7b", provider: "Ollama", size: "~4.7 GB", recommended_ram: "16 GB", best_for: "Reasoning tasks", notes: "Reasoning-focused local model with stronger step-by-step answers." },
    SearchModel { name: "deepseek-r1:8b", provider: "Ollama", size: "~4.9 GB", recommended_ram: "16 GB", best_for: "Reasoning tasks", notes: "Another solid DeepSeek reasoning option for mid-sized hardware." },
    SearchModel { name: "deepseek-r1:14b", provider: "Ollama", size: "~9.0 GB", recommended_ram: "24 GB", best_for: "Stronger reasoning", notes: "For users who want stronger reasoning quality locally." },
    SearchModel { name: "deepseek-r1:32b", provider: "Ollama", size: "~19 GB", recommended_ram: "48 GB+", best_for: "Large reasoning model", notes: "Large local DeepSeek reasoning option for powerful machines." },
    SearchModel { name: "deepseek-coder:6.7b", provider: "Ollama", size: "~3.8 GB", recommended_ram: "16 GB", best_for: "Code generation", notes: "Older but still useful DeepSeek coding model for local development work." },
    SearchModel { name: "codellama:7b", provider: "Ollama", size: "~3.8 GB", recommended_ram: "16 GB", best_for: "Code completion", notes: "Solid baseline code model for local coding tasks." },
    SearchModel { name: "codellama:13b", provider: "Ollama", size: "~7.3 GB", recommended_ram: "24 GB", best_for: "Stronger code generation", notes: "Bigger CodeLlama option when you want better coding quality." },
    SearchModel { name: "codellama:34b", provider: "Ollama", size: "~19 GB", recommended_ram: "48 GB+", best_for: "High-end code assistant", notes: "Large coding model for advanced local development setups." },
    SearchModel { name: "starcoder2:3b", provider: "Ollama", size: "~1.9 GB", recommended_ram: "8 GB", best_for: "Small code model", notes: "Good lightweight option for code-related prompts." },
    SearchModel { name: "starcoder2:7b", provider: "Ollama", size: "~4.2 GB", recommended_ram: "16 GB", best_for: "General coding", notes: "Balanced StarCoder option for local code tasks." },
    SearchModel { name: "starcoder2:15b", provider: "Ollama", size: "~8.9 GB", recommended_ram: "24 GB", best_for: "Heavier coding workflows", notes: "Larger StarCoder model for stronger code outputs." },
    SearchModel { name: "dolphin-llama3:8b", provider: "Ollama", size: "~4.7 GB", recommended_ram: "16 GB", best_for: "Assistant chat", notes: "Community-tuned assistant model based on the Llama family." },
    SearchModel { name: "dolphin-mixtral:8x7b", provider: "Ollama", size: "~26 GB", recommended_ram: "48 GB+", best_for: "Large assistant", notes: "Community-tuned large assistant model for capable systems." },
    SearchModel { name: "neural-chat:7b", provider: "Ollama", size: "~4.1 GB", recommended_ram: "16 GB", best_for: "General conversation", notes: "Conversational local model for everyday interactive use." },
    SearchModel { name: "tinyllama:1.1b", provider: "Ollama", size: "~0.7 GB", recommended_ram: "8 GB", best_for: "Tiny local tests", notes: "Very small and easy to run when you just need something local and quick." },
    SearchModel { name: "smollm2:1.7b", provider: "Ollama", size: "~1.1 GB", recommended_ram: "8 GB", best_for: "Small local assistant", notes: "Light local model for basic prompting on limited hardware." },
    SearchModel { name: "command-r:35b", provider: "Ollama", size: "~20 GB", recommended_ram: "48 GB+", best_for: "Longer-form assistant", notes: "Large assistant model for stronger long-form instruction following." },
    SearchModel { name: "command-r7b:7b", provider: "Ollama", size: "~4.3 GB", recommended_ram: "16 GB", best_for: "Compact enterprise assistant", notes: "Smaller Command-R family option for more moderate local hardware." },
];

enum PendingAction {
    Install {
        model: String,
        handle: JoinHandle<Result<()>>,
        progress_rx: UnboundedReceiver<PullProgress>,
    },
    Run {
        model: String,
        handle: JoinHandle<Result<String>>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DialogChoice {
    Confirm,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExitChoice {
    AppOnly,
    StopOllama,
}

pub struct App {
    current_screen: Screen,
    menu_index: usize,
    menu_focus: bool,
    status: String,
    ollama_available: bool,
    doctor_lines: Vec<String>,
    installed_models: Vec<InstalledModel>,
    search_query: String,
    search_index: usize,
    installed_index: usize,
    run_index: usize,
    run_prompt: String,
    run_prompt_history: Vec<String>,
    run_prompt_history_index: Option<usize>,
    run_chat_history: Vec<ChatTurn>,
    last_run_prompt: String,
    last_run_model: String,
    run_focus: RunFocus,
    run_output_scroll: u16,
    run_output_follow_end: bool,
    last_install_message: Option<String>,
    install_progress_percent: Option<u16>,
    pending_action: Option<PendingAction>,
    remove_index: usize,
    show_install_confirm: bool,
    show_delete_confirm: bool,
    show_exit_confirm: bool,
    show_runtime_help: bool,
    install_dialog_choice: DialogChoice,
    delete_dialog_choice: DialogChoice,
    exit_dialog_choice: ExitChoice,
    runtime_help_title: String,
    runtime_help_lines: Vec<String>,
    cursor_visible: bool,
    cursor_tick: Instant,
    should_quit: bool,
    ollama: OllamaClient,
}

impl App {
    pub fn new() -> Self {
        Self {
            current_screen: Screen::Home,
            menu_index: 0,
            menu_focus: true,
            status: "Starting".to_string(),
            ollama_available: false,
            doctor_lines: Vec::new(),
            installed_models: Vec::new(),
            search_query: String::new(),
            search_index: 0,
            installed_index: 0,
            run_index: 0,
            run_prompt: String::new(),
            run_prompt_history: Vec::new(),
            run_prompt_history_index: None,
            run_chat_history: Vec::new(),
            last_run_prompt: String::new(),
            last_run_model: String::new(),
            run_focus: RunFocus::Prompt,
            run_output_scroll: 0,
            run_output_follow_end: true,
            last_install_message: None,
            install_progress_percent: None,
            pending_action: None,
            remove_index: 0,
            show_install_confirm: false,
            show_delete_confirm: false,
            show_exit_confirm: false,
            show_runtime_help: false,
            install_dialog_choice: DialogChoice::Confirm,
            delete_dialog_choice: DialogChoice::Cancel,
            exit_dialog_choice: ExitChoice::AppOnly,
            runtime_help_title: String::new(),
            runtime_help_lines: Vec::new(),
            cursor_visible: true,
            cursor_tick: Instant::now(),
            should_quit: false,
            ollama: OllamaClient::new(),
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;
        let result = self.run_loop(&mut terminal).await;
        disable_raw_mode()?;
        execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
        terminal.show_cursor()?;
        result
    }

    async fn run_loop(&mut self, terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> Result<()> {
        self.refresh().await;
        while !self.should_quit {
            self.poll_pending_action().await;
            self.tick_cursor();
            terminal.draw(|frame| self.draw(frame))?;
            if event::poll(Duration::from_millis(150))? {
                let evt = event::read()?;
                if let Event::Key(key) = evt {
                    if key.kind == KeyEventKind::Press {
                        self.handle_key(key.code, key.modifiers).await?;
                    }
                }
            }
        }
        Ok(())
    }

    fn tick_cursor(&mut self) {
        if self.cursor_tick.elapsed() >= Duration::from_millis(500) {
            self.cursor_visible = !self.cursor_visible;
            self.cursor_tick = Instant::now();
        }
    }

    fn reset_cursor_blink(&mut self) {
        self.cursor_visible = true;
        self.cursor_tick = Instant::now();
    }

    async fn refresh(&mut self) {
        self.doctor_lines = system_lines().await;
        match self.ollama.list_installed().await {
            Ok(models) => {
                self.ollama_available = true;
                self.installed_models = models;
                self.status = if self.installed_models.is_empty() {
                    "No installed Ollama models found".to_string()
                } else {
                    format!("Loaded {} installed Ollama model(s)", self.installed_models.len())
                };
                self.search_index = self.search_index.min(self.filtered_search_entries().len().saturating_sub(1));
                self.installed_index = self.installed_index.min(self.installed_models.len().saturating_sub(1));
                self.remove_index = self.remove_index.min(self.installed_models.len().saturating_sub(1));
            }
            Err(error) => {
                self.ollama_available = false;
                self.installed_models.clear();
                self.status = format!("Could not reach Ollama: {error}");
            }
        }

        self.run_index = self.run_index.min(self.runnable_models().len().saturating_sub(1));
    }

    fn runnable_models(&self) -> Vec<RuntimeEntry> {
        self.installed_models
            .iter()
            .map(|model| RuntimeEntry {
                name: model.name.clone(),
                provider: "Ollama".to_string(),
                size: model.size.clone(),
                status: model.status.clone(),
            })
            .collect::<Vec<_>>()
    }

    fn removable_models(&self) -> Vec<RemoveEntry> {
        self.installed_models
            .iter()
            .map(|model| RemoveEntry {
                name: model.name.clone(),
                provider: "Ollama".to_string(),
                size: model.size.clone(),
            })
            .collect::<Vec<_>>()
    }

    async fn handle_key(&mut self, key: KeyCode, modifiers: KeyModifiers) -> Result<()> {
        if self.pending_action.is_some() {
            match key {
                KeyCode::Esc => {
                    if let Some(action) = self.pending_action.take() {
                        match action {
                            PendingAction::Install { model, handle, .. } => {
                                handle.abort();
                                self.status = format!("Install cancelled for {model}");
                                self.last_install_message =
                                    Some(format!("Cancelled install for {model}."));
                                self.install_progress_percent = None;
                            }
                            other => {
                                self.pending_action = Some(other);
                                self.status = "A model run is still in progress.".to_string();
                            }
                        }
                    }
                }
                _ => {
                    self.status = "Work is still in progress. Press Esc to cancel an install or wait for the response.".to_string();
                }
            }
            return Ok(());
        }

        if self.show_install_confirm {
            match key {
                KeyCode::Esc => {
                    self.show_install_confirm = false;
                    self.status = "Install cancelled".to_string();
                }
                KeyCode::Left | KeyCode::Right | KeyCode::Up | KeyCode::Down | KeyCode::Tab => {
                    self.install_dialog_choice = match self.install_dialog_choice {
                        DialogChoice::Confirm => DialogChoice::Cancel,
                        DialogChoice::Cancel => DialogChoice::Confirm,
                    };
                }
                KeyCode::Enter => match self.install_dialog_choice {
                    DialogChoice::Confirm => {
                        self.show_install_confirm = false;
                        self.start_install_selected_model().await?;
                    }
                    DialogChoice::Cancel => {
                        self.show_install_confirm = false;
                        self.status = "Install cancelled".to_string();
                    }
                },
                _ => {}
            }
            return Ok(());
        }

        if self.show_runtime_help {
            match key {
                KeyCode::Esc | KeyCode::Enter => {
                    self.show_runtime_help = false;
                    self.status = "Closed help".to_string();
                }
                _ => {}
            }
            return Ok(());
        }

        if self.show_exit_confirm {
            match key {
                KeyCode::Esc => {
                    self.show_exit_confirm = false;
                    self.status = "Exit cancelled".to_string();
                }
                KeyCode::Left | KeyCode::Right | KeyCode::Up | KeyCode::Down | KeyCode::Tab => {
                    self.exit_dialog_choice = match self.exit_dialog_choice {
                        ExitChoice::AppOnly => ExitChoice::StopOllama,
                        ExitChoice::StopOllama => ExitChoice::AppOnly,
                    };
                }
                KeyCode::Enter => match self.exit_dialog_choice {
                    ExitChoice::AppOnly => {
                        self.should_quit = true;
                    }
                    ExitChoice::StopOllama => {
                        match self.ollama.stop_service().await {
                            Ok(()) => {
                                self.status = "Stopped Ollama and closed app".to_string();
                                self.should_quit = true;
                            }
                            Err(error) => {
                                self.show_exit_confirm = false;
                                self.open_runtime_help(
                                    "Could Not Stop Ollama",
                                    vec![
                                        "LLMConsole could not stop the Ollama service.".to_string(),
                                        "".to_string(),
                                        format!("Details: {error}"),
                                        "".to_string(),
                                        "You can still close the app and stop Ollama manually.".to_string(),
                                    ],
                                );
                            }
                        }
                    }
                },
                _ => {}
            }
            return Ok(());
        }

        if self.show_delete_confirm {
            match key {
                KeyCode::Esc => {
                    self.show_delete_confirm = false;
                    self.status = "Delete cancelled".to_string();
                }
                KeyCode::Left | KeyCode::Right | KeyCode::Up | KeyCode::Down | KeyCode::Tab => {
                    self.delete_dialog_choice = match self.delete_dialog_choice {
                        DialogChoice::Confirm => DialogChoice::Cancel,
                        DialogChoice::Cancel => DialogChoice::Confirm,
                    };
                }
                KeyCode::Enter => match self.delete_dialog_choice {
                    DialogChoice::Confirm => self.delete_selected().await?,
                    DialogChoice::Cancel => {
                        self.show_delete_confirm = false;
                        self.status = "Delete cancelled".to_string();
                    }
                },
                _ => {}
            }
            return Ok(());
        }

        match key {
            KeyCode::Esc => {
                if self.ollama_available {
                    self.exit_dialog_choice = ExitChoice::AppOnly;
                    self.show_exit_confirm = true;
                    self.status = "Choose how you want to close the app".to_string();
                } else {
                    self.should_quit = true;
                }
            }
            KeyCode::Tab => self.advance_focus(),
            KeyCode::Backspace if self.current_screen == Screen::Search => {
                self.menu_focus = false;
                self.search_query.pop();
                self.search_index = 0;
                self.reset_cursor_blink();
            }
            KeyCode::Backspace if self.current_screen == Screen::Run => {
                self.menu_focus = false;
                self.run_focus = RunFocus::Prompt;
                self.run_prompt.pop();
                self.run_prompt_history_index = None;
                self.reset_cursor_blink();
            }
            KeyCode::Delete
                if self.current_screen == Screen::Run
                    && !self.menu_focus
                    && self.run_focus == RunFocus::Output =>
            {
                self.run_chat_history.clear();
                self.run_output_scroll = 0;
                self.run_output_follow_end = true;
                self.status = "Cleared chat history".to_string();
            }
            KeyCode::Up => {
                if self.menu_focus {
                    self.move_menu_up();
                } else {
                    self.move_row_up();
                }
            }
            KeyCode::Down => {
                if self.menu_focus {
                    self.move_menu_down();
                } else {
                    self.move_row_down();
                }
            }
            KeyCode::Left => {
                self.menu_focus = true;
                self.status = "Menu focus".to_string();
            }
            KeyCode::Right => {
                if self.current_screen != Screen::Home {
                    self.menu_focus = false;
                    self.status = self.content_focus_label();
                }
            }
            KeyCode::Enter => {
                match self.current_screen {
                    _ if self.menu_focus => {
                        self.current_screen = Screen::all()[self.menu_index].0;
                        if self.current_screen != Screen::Home {
                            self.menu_focus = false;
                        }
                        self.status = self.content_focus_label();
                    }
                    Screen::Run => match self.run_focus {
                        RunFocus::Prompt => self.run_selected_model().await?,
                        RunFocus::Models => {
                            self.status = "Model selected for next run".to_string();
                        }
                        RunFocus::Output => {
                            self.status = "Output focus active".to_string();
                        }
                    },
                    Screen::Search => {
                        if self.filtered_search_entries().is_empty() {
                            self.status = "No matching models to install".to_string();
                        } else {
                            self.install_dialog_choice = DialogChoice::Confirm;
                            self.show_install_confirm = true;
                            self.status = "Review install and press Enter to continue".to_string();
                        }
                    }
                    Screen::Remove => {
                        if self.removable_models().is_empty() {
                            self.status = "No installed models to remove".to_string();
                        } else {
                            self.delete_dialog_choice = DialogChoice::Cancel;
                            self.show_delete_confirm = true;
                            self.status = "Review removal and press Enter to continue".to_string();
                        }
                    }
                    _ => {
                        self.current_screen = Screen::all()[self.menu_index].0;
                    }
                }
            }
            KeyCode::Char(c)
                if !modifiers.contains(KeyModifiers::CONTROL)
                    && self.current_screen == Screen::Search =>
            {
                self.menu_focus = false;
                self.search_query.push(c);
                self.search_index = 0;
                self.reset_cursor_blink();
            }
            KeyCode::Char(c)
                if !modifiers.contains(KeyModifiers::CONTROL)
                    && self.current_screen == Screen::Run =>
            {
                self.menu_focus = false;
                self.run_focus = RunFocus::Prompt;
                self.run_prompt.push(c);
                self.run_prompt_history_index = None;
                self.reset_cursor_blink();
                self.status = "Run prompt ready for typing".to_string();
            }
            _ => {}
        }
        Ok(())
    }

    fn advance_focus(&mut self) {
        if self.menu_focus {
            if self.current_screen != Screen::Home {
                self.menu_focus = false;
                self.status = self.content_focus_label();
            }
            return;
        }

        if self.current_screen == Screen::Run {
            self.step_run_focus_forward();
        } else {
            self.menu_focus = true;
            self.status = "Menu focus".to_string();
        }
    }

    fn step_run_focus_forward(&mut self) {
        self.menu_focus = false;
        self.run_focus = match self.run_focus {
            RunFocus::Prompt => RunFocus::Models,
            RunFocus::Models => RunFocus::Output,
            RunFocus::Output => RunFocus::Prompt,
        };
        self.status = self.content_focus_label();
    }

    fn content_focus_label(&self) -> String {
        match self.current_screen {
            Screen::Search => "Search ready: type to filter and use Up/Down to choose".to_string(),
            Screen::Installed => "Installed models ready".to_string(),
            Screen::Run => match self.run_focus {
                RunFocus::Prompt => "Run prompt ready for typing".to_string(),
                RunFocus::Models => "Model list ready".to_string(),
                RunFocus::Output => "Output ready to scroll".to_string(),
            },
            Screen::Remove => "Remove list ready".to_string(),
            Screen::Doctor => "System Check ready".to_string(),
            Screen::Settings => "Settings coming next".to_string(),
            Screen::Home => "Home".to_string(),
        }
    }

    fn move_menu_up(&mut self) {
        self.menu_index = self.menu_index.saturating_sub(1);
        self.current_screen = Screen::all()[self.menu_index].0;
    }

    fn move_menu_down(&mut self) {
        self.menu_index = (self.menu_index + 1).min(Screen::all().len() - 1);
        self.current_screen = Screen::all()[self.menu_index].0;
    }

    fn move_row_up(&mut self) {
        match self.current_screen {
            Screen::Search if !self.filtered_search_entries().is_empty() => {
                self.search_index = self.search_index.saturating_sub(1);
            }
            Screen::Installed if !self.runnable_models().is_empty() => {
                self.installed_index = self.installed_index.saturating_sub(1);
            }
            Screen::Run if self.run_focus == RunFocus::Prompt => {
                self.history_up();
            }
            Screen::Run if self.run_focus == RunFocus::Models && !self.runnable_models().is_empty() => {
                self.run_index = self.run_index.saturating_sub(1);
            }
            Screen::Run if self.run_focus == RunFocus::Output => {
                if self.run_output_follow_end {
                    self.run_output_follow_end = false;
                    self.run_output_scroll = 1;
                } else {
                    self.run_output_scroll = self.run_output_scroll.saturating_add(1);
                }
            }
            Screen::Remove if !self.removable_models().is_empty() => {
                self.remove_index = self.remove_index.saturating_sub(1);
            }
            _ => {}
        }
    }

    fn move_row_down(&mut self) {
        match self.current_screen {
            Screen::Search if !self.filtered_search_entries().is_empty() => {
                self.search_index =
                    (self.search_index + 1).min(self.filtered_search_entries().len().saturating_sub(1));
            }
            Screen::Installed if !self.runnable_models().is_empty() => {
                self.installed_index =
                    (self.installed_index + 1).min(self.runnable_models().len().saturating_sub(1));
            }
            Screen::Run if self.run_focus == RunFocus::Prompt => {
                self.history_down();
            }
            Screen::Run if self.run_focus == RunFocus::Models && !self.runnable_models().is_empty() => {
                self.run_index =
                    (self.run_index + 1).min(self.runnable_models().len().saturating_sub(1));
            }
            Screen::Run if self.run_focus == RunFocus::Output => {
                if self.run_output_scroll > 1 {
                    self.run_output_scroll = self.run_output_scroll.saturating_sub(1);
                } else {
                    self.run_output_scroll = 0;
                    self.run_output_follow_end = true;
                }
            }
            Screen::Remove if !self.removable_models().is_empty() => {
                self.remove_index =
                    (self.remove_index + 1).min(self.removable_models().len().saturating_sub(1));
            }
            _ => {}
        }
    }

    fn history_up(&mut self) {
        if self.run_prompt_history.is_empty() {
            self.status = "No prompt history yet".to_string();
            return;
        }

        let next_index = match self.run_prompt_history_index {
            Some(index) => index.saturating_sub(1),
            None => self.run_prompt_history.len().saturating_sub(1),
        };
        self.run_prompt_history_index = Some(next_index);
        self.run_prompt = self.run_prompt_history[next_index].clone();
        self.reset_cursor_blink();
        self.status = format!(
            "Prompt history {}/{}",
            next_index + 1,
            self.run_prompt_history.len()
        );
    }

    fn history_down(&mut self) {
        if self.run_prompt_history.is_empty() {
            self.status = "No prompt history yet".to_string();
            return;
        }

        match self.run_prompt_history_index {
            Some(index) if index + 1 < self.run_prompt_history.len() => {
                let next_index = index + 1;
                self.run_prompt_history_index = Some(next_index);
                self.run_prompt = self.run_prompt_history[next_index].clone();
                self.status = format!(
                    "Prompt history {}/{}",
                    next_index + 1,
                    self.run_prompt_history.len()
                );
            }
            _ => {
                self.run_prompt_history_index = None;
                self.run_prompt.clear();
                self.status = "Prompt history cleared".to_string();
            }
        }
        self.reset_cursor_blink();
    }

    async fn run_selected_model(&mut self) -> Result<()> {
        let runnable_models = self.runnable_models();
        if runnable_models.is_empty() {
            self.status = "No runnable models available to run".to_string();
            return Ok(());
        }

        let prompt = self.run_prompt.trim();
        if prompt.is_empty() {
            self.status = "Enter a prompt before running a model".to_string();
            return Ok(());
        }

        let prompt_to_store = prompt.to_string();
        if self
            .run_prompt_history
            .last()
            .map(|last| last != &prompt_to_store)
            .unwrap_or(true)
        {
            self.run_prompt_history.push(prompt_to_store.clone());
            if self.run_prompt_history.len() > 12 {
                let drain_to = self.run_prompt_history.len() - 12;
                self.run_prompt_history.drain(0..drain_to);
            }
        }
        self.run_prompt_history_index = None;

        let model = runnable_models
            .get(self.run_index)
            .cloned()
            .unwrap_or_else(|| runnable_models[0].clone());

        self.status = format!("Running {}...", model.name);
        self.last_run_prompt = prompt_to_store.clone();
        self.last_run_model = model.name.clone();
        self.run_prompt.clear();
        self.run_prompt_history_index = None;
        self.run_focus = RunFocus::Output;
        self.run_output_scroll = 0;
        self.run_output_follow_end = true;
        let label = model.name.clone();
        if !self.ollama_available {
            self.open_runtime_help(&ollama_help_title(), ollama_help_lines("run this model"));
            return Ok(());
        }
        let client = self.ollama.clone();
        let model_for_task = model.name.clone();
        let handle = tokio::spawn(async move { client.generate(&model_for_task, &prompt_to_store).await });
        self.pending_action = Some(PendingAction::Run { model: label, handle });

        Ok(())
    }

    async fn start_install_selected_model(&mut self) -> Result<()> {
        let filtered = self.filtered_search_entries();
        if filtered.is_empty() {
            self.status = "No matching models to install".to_string();
            return Ok(());
        }

        let model = filtered
            .get(self.search_index)
            .cloned()
            .unwrap_or_else(|| filtered[0].clone());

        if !self.ollama_available {
            self.open_runtime_help(&ollama_help_title(), ollama_help_lines("install models"));
            self.last_install_message = Some("Set up Ollama, then retry install.".to_string());
            return Ok(());
        }

        self.status = format!("Installing {}...", model.name);
        self.last_install_message = Some(format!("Installing {}...", model.name));
        self.install_progress_percent = None;
        let client = self.ollama.clone();
        let model_name = model.name.clone();
        let (progress_tx, progress_rx) = unbounded_channel();
        let handle = tokio::spawn(async move { client.pull_with_progress(&model_name, progress_tx).await });
        self.pending_action = Some(PendingAction::Install {
            model: model.name,
            handle,
            progress_rx,
        });

        Ok(())
    }

    async fn poll_pending_action(&mut self) {
        let Some(action) = self.pending_action.take() else {
            return;
        };

        match action {
            PendingAction::Install { model, handle, mut progress_rx } => {
                while let Ok(progress) = progress_rx.try_recv() {
                    self.update_install_progress(&progress.line);
                }
                if handle.is_finished() {
                    match handle.await {
                        Ok(Ok(())) => {
                            self.status = format!("Installed {model}");
                            self.last_install_message =
                                Some(format!("Installed {model} successfully."));
                            self.install_progress_percent = Some(100);
                            self.refresh().await;
                        }
                        Ok(Err(error)) => {
                            self.status = format!("Install failed: {error}");
                            self.last_install_message =
                                Some(format!("Install failed for {model}: {error}"));
                            self.install_progress_percent = None;
                        }
                        Err(error) => {
                            self.status = format!("Install task failed: {error}");
                            self.last_install_message =
                                Some(format!("Install task failed for {model}: {error}"));
                            self.install_progress_percent = None;
                        }
                    }
                } else {
                    self.pending_action = Some(PendingAction::Install { model, handle, progress_rx });
                }
            }
            PendingAction::Run { model, handle } => {
                if handle.is_finished() {
                    match handle.await {
                        Ok(Ok(output)) => {
                            self.run_chat_history.push(ChatTurn {
                                prompt: self.last_run_prompt.clone(),
                                response: output,
                                model: model.clone(),
                                timestamp: Local::now().format("%H:%M").to_string(),
                            });
                            if self.run_chat_history.len() > 24 {
                                let drain_to = self.run_chat_history.len() - 24;
                                self.run_chat_history.drain(0..drain_to);
                            }
                            self.run_output_scroll = 0;
                            self.run_output_follow_end = true;
                            self.status = format!("Completed response from {model}");
                        }
                        Ok(Err(error)) => {
                            self.run_chat_history.push(ChatTurn {
                                prompt: self.last_run_prompt.clone(),
                                response: format!("Run failed: {error}"),
                                model: model.clone(),
                                timestamp: Local::now().format("%H:%M").to_string(),
                            });
                            self.run_output_scroll = 0;
                            self.run_output_follow_end = true;
                            self.status = format!("Run failed: {error}");
                        }
                        Err(error) => {
                            self.run_chat_history.push(ChatTurn {
                                prompt: self.last_run_prompt.clone(),
                                response: format!("Run task failed: {error}"),
                                model: model.clone(),
                                timestamp: Local::now().format("%H:%M").to_string(),
                            });
                            self.run_output_scroll = 0;
                            self.run_output_follow_end = true;
                            self.status = format!("Run task failed: {error}");
                        }
                    }
                } else {
                    self.pending_action = Some(PendingAction::Run { model, handle });
                }
            }
        }
    }

    fn filtered_search_entries(&self) -> Vec<SearchEntry> {
        let query = self.search_query.trim().to_lowercase();
        let entries = SEARCH_MODELS
            .iter()
            .map(|model| SearchEntry {
                name: model.name.to_string(),
                provider: model.provider.to_string(),
                size: model.size.to_string(),
                recommended_ram: model.recommended_ram.to_string(),
                best_for: model.best_for.to_string(),
                notes: model.notes.to_string(),
                installed: self.installed_models.iter().any(|item| item.name == model.name),
            })
            .filter(|model| {
                if query.is_empty() {
                    true
                } else {
                    model.name.to_lowercase().contains(&query)
                        || model.notes.to_lowercase().contains(&query)
                        || model.provider.to_lowercase().contains(&query)
                }
            })
            .collect::<Vec<_>>();

        entries
    }

    async fn delete_selected(&mut self) -> Result<()> {
        self.show_delete_confirm = false;
        let removable = self.removable_models();
        if removable.is_empty() {
            self.status = "No model selected".to_string();
            return Ok(());
        }
        let index = self.remove_index.min(removable.len() - 1);
        let model = removable[index].clone();
        match self.ollama.delete(&model.name).await {
            Ok(()) => {
                self.status = format!("Removed {}", model.name);
                self.refresh().await;
            }
            Err(error) => {
                self.status = format!("Remove failed: {error}");
            }
        }
        Ok(())
    }

    fn render_cursor(&self, active: bool) -> &'static str {
        if active && self.cursor_visible {
            "|"
        } else {
            ""
        }
    }

    fn update_install_progress(&mut self, line: &str) {
        if let Some(percent) = extract_percent(line) {
            self.install_progress_percent = Some(percent);
            self.last_install_message = Some(format!("Installing... {percent}%"));
        } else if self.last_install_message.is_none() {
            self.last_install_message = Some("Installing...".to_string());
        }
    }

    fn draw(&self, frame: &mut Frame) {
        frame.render_widget(Block::default().style(Style::default().bg(BG)), frame.area());

        let dialog = centered_rect(88, 84, frame.area());
        frame.render_widget(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(BORDER))
                .style(Style::default().bg(PANEL)),
            dialog,
        );

        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(1), Constraint::Length(1)])
            .split(dialog.inner(Margin::new(1, 1)));

        self.draw_header(frame, layout[0]);

        let body = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(24), Constraint::Min(1)])
            .split(layout[1]);

        self.draw_menu(frame, body[0]);
        self.draw_content(frame, body[1]);
        self.draw_footer(frame, layout[2]);

        if self.show_install_confirm {
            self.draw_install_confirm_modal(frame);
        } else if self.show_runtime_help {
            self.draw_runtime_help_modal(frame);
        } else if self.show_exit_confirm {
            self.draw_exit_confirm_modal(frame);
        } else if self.show_delete_confirm {
            self.draw_confirm_modal(frame);
        } else if matches!(self.pending_action, Some(PendingAction::Install { .. })) {
            self.draw_install_progress_modal(frame);
        }
    }

    fn draw_header(&self, frame: &mut Frame, area: Rect) {
        let header = Paragraph::new(Line::from(Span::styled(
            "LLMConsole - Interactive Terminal UI for Managing Local LLMs",
            Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
        )))
        .style(Style::default().bg(PANEL));
        frame.render_widget(header, area);
    }

    fn draw_menu(&self, frame: &mut Frame, area: Rect) {
        let items = Screen::all()
            .iter()
            .enumerate()
            .map(|(idx, (_, label))| {
                let style = if idx == self.menu_index {
                    Style::default()
                        .fg(ACTIVE_FG)
                        .bg(ACTIVE_BG)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(TEXT)
                };
                ListItem::new(Line::from(Span::styled(format!(" {label}"), style)))
            })
            .collect::<Vec<_>>();

        let list = List::new(items).block(if self.menu_focus {
            focus_block("Menu", true)
        } else {
            panel_block("Menu")
        });
        frame.render_widget(list, area);
    }

    fn draw_content(&self, frame: &mut Frame, area: Rect) {
        match self.current_screen {
            Screen::Home => self.draw_home(frame, area),
            Screen::Search => self.draw_search(frame, area),
            Screen::Installed => self.draw_installed(frame, area),
            Screen::Run => self.draw_run(frame, area),
            Screen::Remove => self.draw_remove(frame, area),
            Screen::Doctor => self.draw_doctor(frame, area),
            Screen::Settings => self.draw_placeholder(frame, area, "Settings", "Provider preferences and storage configuration will live here."),
        }
    }

    fn draw_home(&self, frame: &mut Frame, area: Rect) {
        let lines = vec![
            Line::from(Span::styled(
                "Manage local models from one terminal workflow.",
                Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "Search, install, run, inspect, and remove Ollama models.",
                Style::default().fg(MUTED),
            )),
            Line::from(""),
            Line::from(Span::styled(
                format!(
                    "Provider status: Ollama {}",
                    if self.ollama_available { "available" } else { "unavailable" },
                ),
                Style::default().fg(if self.ollama_available { SUCCESS } else { WARN }),
            )),
            Line::from(Span::styled(
                format!("Runnable models: {}", self.runnable_models().len()),
                Style::default().fg(TEXT),
            )),
            Line::from(""),
            Line::from(Span::styled(
                format!("Current status: {}", self.status),
                Style::default().fg(TEXT),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "Controls",
                Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                "Up/Down: move in the active panel",
                Style::default().fg(MUTED),
            )),
            Line::from(Span::styled(
                "Left/Right: switch between the menu and the current screen",
                Style::default().fg(MUTED),
            )),
            Line::from(Span::styled(
                "Tab: move between prompt, models, and output on Run Model",
                Style::default().fg(MUTED),
            )),
            Line::from(Span::styled(
                "Enter: confirm or open the selected action",
                Style::default().fg(MUTED),
            )),
            Line::from(Span::styled(
                "Backspace: edit the active text field",
                Style::default().fg(MUTED),
            )),
            Line::from(Span::styled(
                "Esc: close dialogs, cancel installs, or open the exit menu",
                Style::default().fg(MUTED),
            )),
        ];
        let block = Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .block(panel_block("Home"));
        frame.render_widget(block, area);
    }

    fn draw_doctor(&self, frame: &mut Frame, area: Rect) {
        let lines = self
            .doctor_lines
            .iter()
            .map(|line| {
                let style = if line.contains("Reachable") || line.contains("Found") {
                    Style::default().fg(SUCCESS)
                } else if line.contains("Missing") || line.contains("Unavailable") {
                    Style::default().fg(WARN)
                } else {
                    Style::default().fg(MUTED)
                };
                Line::from(vec![
                    Span::styled("• ", Style::default().fg(ACCENT)),
                    Span::styled(line.clone(), style),
                ])
            })
            .collect::<Vec<_>>();
        let widget = Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .block(panel_block("System Check"));
        frame.render_widget(widget, area);
    }

    fn draw_search(&self, frame: &mut Frame, area: Rect) {
        let filtered = self.filtered_search_entries();
        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(4),
                Constraint::Min(1),
                Constraint::Length(3),
            ])
            .split(area);

        let result_count = filtered.len();
        let summary_text = if self.ollama_available {
            format!(
                "Browse curated Ollama models to install and run locally. {} result(s) visible.",
                result_count
            )
        } else {
            format!(
                "Ollama is not reachable. Start it to install and run models. {} result(s) visible.",
                result_count
            )
        };
        let summary = Paragraph::new(summary_text)
            .style(Style::default().fg(MUTED))
            .block(panel_block("Search"));
        frame.render_widget(summary, layout[0]);

        let query_cursor = self.render_cursor(!self.menu_focus && self.current_screen == Screen::Search);
        let query_value = if self.search_query.is_empty() {
            let placeholder = if !self.menu_focus && self.cursor_visible {
                "Type a model tag here…|"
            } else {
                "Type a model tag here…"
            };
            Span::styled(placeholder, Style::default().fg(MUTED))
        } else {
            Span::styled(
                format!("{}{}", self.search_query, query_cursor),
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            )
        };
        let query_block = if self.menu_focus {
            panel_block("Query")
        } else {
            focus_block("Query", true)
        };
        let query = Paragraph::new(Line::from(vec![
            Span::styled("> ", Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)),
            query_value,
        ]))
            .style(Style::default().fg(TEXT))
            .block(query_block);
        frame.render_widget(query, layout[1]);

        let results_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
            .split(layout[2]);

        let result_lines = if filtered.is_empty() {
            vec![
                Line::from(Span::styled("No matching models", Style::default().fg(MUTED).add_modifier(Modifier::BOLD))),
                Line::from(""),
                Line::from(Span::styled(
                    "Try a broader query like llama, phi, mistral, qwen, or a full Ollama tag.",
                    Style::default().fg(MUTED),
                )),
            ]
        } else {
            let mut lines = vec![];

            lines.extend(filtered.iter().enumerate().map(|(idx, model)| {
                let provider_label = if model.installed {
                    "Ready"
                } else {
                    "Ollama"
                };

                    let style = if idx == self.search_index {
                        Style::default()
                            .fg(ACTIVE_FG)
                            .bg(ACTIVE_BG)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(TEXT)
                    };

                Line::from(Span::styled(
                    format!(
                        "{} {}  {}",
                        if idx == self.search_index { ">" } else { " " },
                        truncate_middle(&model.name, 50),
                        provider_label
                    ),
                    style,
                ))
            }));

            lines
        };

        let results_visible_rows = results_layout[0].height.saturating_sub(2) as usize;
        let results_scroll = list_scroll_offset(self.search_index, results_visible_rows);

        let results = Paragraph::new(result_lines)
            .wrap(Wrap { trim: false })
            .scroll((results_scroll as u16, 0))
            .block(if self.menu_focus {
                panel_block("Search Results")
            } else {
                focus_block("Search Results", true)
            });
        frame.render_widget(results, results_layout[0]);

        let details_lines = if let Some(model) = filtered.get(self.search_index).or_else(|| filtered.first()) {
            let status_text = if model.installed {
                "Installed"
            } else {
                "Available"
            };
            vec![
                Line::from(Span::styled(model.name.as_str(), Style::default().fg(TEXT).add_modifier(Modifier::BOLD))),
                Line::from(""),
                Line::from(vec![
                    Span::styled("Provider: ", Style::default().fg(MUTED)),
                    Span::styled(model.provider.as_str(), Style::default().fg(TEXT)),
                ]),
                Line::from(vec![
                    Span::styled("Size: ", Style::default().fg(MUTED)),
                    Span::styled(model.size.as_str(), Style::default().fg(TEXT)),
                ]),
                Line::from(vec![
                    Span::styled("Status: ", Style::default().fg(MUTED)),
                    Span::styled(
                        status_text,
                        Style::default().fg(if model.installed { SUCCESS } else { TEXT }),
                    ),
                ]),
                Line::from(vec![
                    Span::styled("Best for: ", Style::default().fg(MUTED)),
                    Span::styled(model.best_for.as_str(), Style::default().fg(TEXT)),
                ]),
                Line::from(vec![
                    Span::styled("Suggested RAM: ", Style::default().fg(MUTED)),
                    Span::styled(model.recommended_ram.as_str(), Style::default().fg(TEXT)),
                ]),
                Line::from(vec![
                    Span::styled("Action: ", Style::default().fg(MUTED)),
                    Span::styled(
                        if self.ollama_available {
                            "Enter to install"
                        } else {
                            "Open help to set up Ollama"
                        },
                        Style::default().fg(if self.ollama_available {
                            TEXT
                        } else {
                            WARN
                        }),
                    ),
                ]),
                Line::from(""),
                Line::from(Span::styled(model.notes.as_str(), Style::default().fg(MUTED))),
            ]
        } else {
            vec![
                Line::from(Span::styled("No result selected.", Style::default().fg(MUTED))),
                Line::from(""),
                Line::from(Span::styled("Type a search query to start browsing models.", Style::default().fg(MUTED))),
            ]
        };
        let details = Paragraph::new(details_lines)
            .wrap(Wrap { trim: true })
            .block(panel_block("Selected Model"));
        frame.render_widget(details, results_layout[1]);

        let footer_lines = vec![Line::from(Span::styled(
            if let Some(message) = &self.last_install_message {
                message.as_str()
            } else {
                "Type to search · Up/Down choose · Enter install"
            },
            Style::default().fg(if self.last_install_message.is_some() { TEXT } else { MUTED }),
        ))];
        let hint = Paragraph::new(footer_lines)
            .wrap(Wrap { trim: false })
            .block(panel_block("Controls"));
        frame.render_widget(hint, layout[3]);
    }

    fn draw_installed(&self, frame: &mut Frame, area: Rect) {
        let installed = self.runnable_models();
        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Min(1)])
            .split(area);

        let summary = Paragraph::new(format!(
            "{} installed model(s) available.",
            installed.len()
        ))
        .style(Style::default().fg(MUTED))
        .block(panel_block("Installed"));
        frame.render_widget(summary, layout[0]);

        let content = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(64), Constraint::Percentage(36)])
            .split(layout[1]);

        let rows = if installed.is_empty() {
            vec![Row::new(vec!["No installed models", "-", "-", "-"])]
        } else {
            installed
                .iter()
                .map(|model| {
                    Row::new(vec![
                        model.name.clone(),
                        model.provider.clone(),
                        model.size.clone(),
                        model.status.clone(),
                    ])
                })
                .collect()
        };
        let widths = [
            Constraint::Percentage(48),
            Constraint::Percentage(18),
            Constraint::Percentage(16),
            Constraint::Percentage(18),
        ];
        let table = Table::new(rows, widths)
            .header(
                Row::new(vec!["Name", "Provider", "Size", "Status"]).style(
                    Style::default()
                        .fg(TEXT)
                        .bg(PANEL_ALT)
                        .add_modifier(Modifier::BOLD),
                ),
            )
            .row_highlight_style(
                Style::default()
                    .fg(ACTIVE_FG)
                    .bg(ACTIVE_BG)
                    .add_modifier(Modifier::BOLD),
            )
            .block(if self.menu_focus {
                panel_block("Installed Models")
            } else {
                focus_block("Installed Models", true)
            });

        let mut state = TableStateCompat::default(self.installed_index);
        frame.render_stateful_widget(table, content[0], &mut state.0);

        let details_lines = if let Some(model) = installed
            .get(self.installed_index)
            .or_else(|| installed.first())
        {
            vec![
                Line::from(Span::styled(
                    model.name.as_str(),
                    Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled("Status: ", Style::default().fg(MUTED)),
                    Span::styled(model.status.as_str(), Style::default().fg(SUCCESS)),
                ]),
                Line::from(vec![
                    Span::styled("Size: ", Style::default().fg(MUTED)),
                    Span::styled(model.size.as_str(), Style::default().fg(TEXT)),
                ]),
                Line::from(vec![
                    Span::styled("Provider: ", Style::default().fg(MUTED)),
                    Span::styled(model.provider.as_str(), Style::default().fg(TEXT)),
                ]),
            ]
        } else {
            vec![
                Line::from(Span::styled("No installed models found.", Style::default().fg(MUTED).add_modifier(Modifier::BOLD))),
                Line::from(""),
                Line::from(Span::styled(
                    "Open Search Models to install an Ollama model.",
                    Style::default().fg(MUTED),
                )),
            ]
        };
        let details = Paragraph::new(details_lines)
            .wrap(Wrap { trim: true })
            .block(panel_block("Selected Model"));
        frame.render_widget(details, content[1]);
    }

    fn draw_run(&self, frame: &mut Frame, area: Rect) {
        let runnable_models = self.runnable_models();
        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(14),
                Constraint::Length(7),
                Constraint::Length(3),
            ])
            .split(area);

        let selected_model = runnable_models
            .get(self.run_index)
            .or_else(|| runnable_models.first());

        let summary = Paragraph::new(if let Some(model) = selected_model {
            format!(
                "Selected: {}  ·  {} installed  ·  Enter to run",
                truncate_middle(&model.name, 48),
                runnable_models.len()
            )
        } else {
            "No installed models available yet.".to_string()
        })
        .style(Style::default().fg(MUTED))
        .block(panel_block("Run"));
        frame.render_widget(summary, layout[0]);

        let bottom = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(68), Constraint::Percentage(32)])
            .split(layout[2]);

        let prompt_cursor = self.render_cursor(!self.menu_focus && self.run_focus == RunFocus::Prompt);
        let prompt_value = if self.run_prompt.is_empty() {
            let placeholder = if !self.menu_focus && self.run_focus == RunFocus::Prompt && self.cursor_visible {
                "Ask something…|"
            } else {
                "Ask something…"
            };
            Line::from(vec![
                Span::styled("> ", Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)),
                Span::styled(placeholder, Style::default().fg(MUTED)),
            ])
        } else {
            Line::from(vec![
                Span::styled("> ", Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)),
                Span::styled(
                    format!("{}{}", self.run_prompt, prompt_cursor),
                    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                ),
            ])
        };
        let prompt = Paragraph::new(prompt_value)
            .style(Style::default().fg(TEXT))
            .wrap(Wrap { trim: true })
            .block(focus_block("Message", self.run_focus == RunFocus::Prompt));
        frame.render_widget(prompt, bottom[0]);

        let model_lines = if runnable_models.is_empty() {
            vec![Line::from(Span::styled("No installed models found.", Style::default().fg(MUTED)))]
        } else {
            runnable_models
                .iter()
                .enumerate()
                .map(|(idx, model)| {
                    let style = if idx == self.run_index {
                        Style::default()
                            .fg(ACTIVE_FG)
                            .bg(ACTIVE_BG)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(TEXT)
                    };
                    Line::from(Span::styled(
                        format!(
                            "{} {}",
                            if idx == self.run_index { ">" } else { " " },
                            truncate_middle(&format!("{} [{}]", model.name, model.provider), 42),
                        ),
                        style,
                    ))
                })
                .collect::<Vec<_>>()
        };
        let model_list = Paragraph::new(model_lines)
            .wrap(Wrap { trim: true })
            .block(focus_block("Models", self.run_focus == RunFocus::Models));
        frame.render_widget(model_list, bottom[1]);

        let chat_lines = if self.run_chat_history.is_empty() {
            if self.pending_action.is_some() {
                vec![
                    Line::from(Span::styled(
                        "Assistant",
                        Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                    )),
                    Line::from(""),
                    Line::from(Span::styled("Thinking...", Style::default().fg(MUTED))),
                ]
            } else if runnable_models.is_empty() {
                vec![
                    Line::from(Span::styled(
                        "Assistant",
                        Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                    )),
                    Line::from(""),
                    Line::from(Span::styled(
                        "Install a model first, then come back here to chat.",
                        Style::default().fg(MUTED),
                    )),
                ]
            } else {
                vec![
                    Line::from(Span::styled(
                        "Assistant",
                        Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                    )),
                    Line::from(""),
                    Line::from(Span::styled(
                        "Run a prompt to see the response here.",
                        Style::default().fg(MUTED),
                    )),
                ]
            }
        } else {
            let mut lines = Vec::new();
            for (idx, turn) in self.run_chat_history.iter().enumerate() {
                if idx > 0 {
                    lines.push(Line::from(""));
                }
                lines.push(Line::from(vec![
                    Span::styled("You", Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)),
                    Span::styled(
                        format!("  {}", turn.timestamp),
                        Style::default().fg(MUTED),
                    ),
                ]));
                lines.extend(
                    turn.prompt
                        .trim()
                        .lines()
                        .map(|line| Line::from(Span::styled(line.to_string(), Style::default().fg(TEXT)))),
                );
                lines.push(Line::from(""));
                let assistant_title = if turn.model.is_empty() {
                    "Assistant".to_string()
                } else {
                    format!("Assistant · {}", truncate_middle(&turn.model, 32))
                };
                lines.push(Line::from(vec![
                    Span::styled(
                        assistant_title,
                        Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("  {}", turn.timestamp),
                        Style::default().fg(MUTED),
                    ),
                ]));
                lines.extend(
                    turn.response
                        .trim()
                        .lines()
                        .map(|line| Line::from(Span::styled(line.to_string(), Style::default().fg(TEXT)))),
                );
            }
            lines
        };

        let output_lines = chat_lines.len();
        let visible_rows = layout[1].height.saturating_sub(2) as usize;
        let max_scroll = output_lines.saturating_sub(visible_rows);
        let effective_scroll = if self.run_output_follow_end {
            max_scroll
        } else {
            max_scroll.saturating_sub(self.run_output_scroll as usize)
        };
        let has_more_above = effective_scroll > 0;
        let has_more_below = output_lines > (effective_scroll + visible_rows);
        let output_block = focus_block("Chat", self.run_focus == RunFocus::Output);
        frame.render_widget(output_block, layout[1]);
        let output_inner = layout[1].inner(Margin::new(1, 1));
        let output_layout = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(1), Constraint::Length(2)])
            .split(output_inner);

        let output = Paragraph::new(chat_lines)
            .style(Style::default().fg(TEXT))
            .wrap(Wrap { trim: true })
            .scroll((effective_scroll as u16, 0));
        frame.render_widget(output, output_layout[0]);

        let indicator = Paragraph::new(build_scroll_indicator(
            output_lines,
            visible_rows,
            effective_scroll,
        ))
        .style(Style::default().fg(MUTED).bg(PANEL))
        .alignment(ratatui::layout::Alignment::Center);
        frame.render_widget(indicator, output_layout[1]);

        let hint = Paragraph::new(if self.run_focus == RunFocus::Output && (has_more_above || has_more_below) {
            if self.run_output_follow_end {
                "Following latest · Tab switch area · Up/Down scroll chat · Delete clear chat · Left menu"
            } else {
                "Browsing history · Tab switch area · Up/Down scroll chat · Delete clear chat · Left menu"
            }
        } else if self.run_focus == RunFocus::Models {
            "Tab switch area · Up/Down choose model · Left menu"
        } else {
            "Enter send · Tab switch area · Up/Down history · Left menu · Backspace edit"
        })
            .style(Style::default().fg(MUTED))
            .block(panel_block("Controls"));
        frame.render_widget(hint, layout[3]);
    }

    fn draw_remove(&self, frame: &mut Frame, area: Rect) {
        let removable = self.removable_models();
        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(3)])
            .split(area);

        let rows = if removable.is_empty() {
            vec![Row::new(vec!["No removable models", "-", "-", "-"])]
        } else {
            removable
                .iter()
                .map(|model| {
                    Row::new(vec![
                        model.name.clone(),
                        model.provider.clone(),
                        model.size.clone(),
                        "Press Enter".to_string(),
                    ])
                })
                .collect()
        };
        let widths = [
            Constraint::Percentage(45),
            Constraint::Percentage(18),
            Constraint::Percentage(15),
            Constraint::Percentage(22),
        ];
        let table = Table::new(rows, widths)
            .header(
                Row::new(vec!["Name", "Provider", "Size", "Action"]).style(
                    Style::default()
                        .fg(TEXT)
                        .bg(PANEL_ALT)
                        .add_modifier(Modifier::BOLD),
                ),
            )
            .row_highlight_style(
                Style::default()
                    .fg(ACTIVE_FG)
                    .bg(ACTIVE_BG)
                    .add_modifier(Modifier::BOLD),
            )
            .block(if self.menu_focus {
                panel_block("Remove Model")
            } else {
                focus_block("Remove Model", true)
            });

        let mut state = TableStateCompat::default(self.remove_index);
        frame.render_stateful_widget(table, layout[0], &mut state.0);

        let hint = Paragraph::new(if removable.is_empty() {
            "No installed models available to remove yet."
        } else {
            "Up/Down choose · Enter remove"
        })
            .style(Style::default().fg(MUTED))
            .block(panel_block("Controls"));
        frame.render_widget(hint, layout[1]);
    }

    fn draw_placeholder(&self, frame: &mut Frame, area: Rect, title: &str, body: &str) {
        let widget = Paragraph::new(body)
            .style(Style::default().fg(MUTED))
            .wrap(Wrap { trim: true })
            .block(panel_block(title));
        frame.render_widget(widget, area);
    }

    fn draw_footer(&self, frame: &mut Frame, area: Rect) {
        let footer_text = if let Some(action) = &self.pending_action {
            match action {
                PendingAction::Install { model, .. } => format!(" Installing {model}..."),
                PendingAction::Run { model, .. } => format!(" Running {model}..."),
            }
        } else {
            self.status.clone()
        };
        let footer = Paragraph::new(footer_text)
            .style(Style::default().fg(ACCENT).bg(PANEL).add_modifier(Modifier::BOLD));
        frame.render_widget(footer, area);
    }

    fn draw_confirm_modal(&self, frame: &mut Frame) {
        let popup_area = centered_rect(60, 20, frame.area());
        frame.render_widget(Clear, popup_area);
        let removable = self.removable_models();
        let selected = removable
            .get(self.remove_index)
            .or_else(|| removable.first());
        let paragraph = Paragraph::new(vec![
            Line::from(Span::styled(
                "Remove model",
                Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(Span::styled(
                format!(
                    "Delete {}?",
                    selected.map(|model| model.name.as_str()).unwrap_or("selected model")
                ),
                Style::default().fg(TEXT),
            )),
            Line::from(Span::styled(
                format!(
                    "Provider: {}",
                    selected
                        .map(|model| model.provider.as_str())
                        .unwrap_or("-")
                ),
                Style::default().fg(MUTED),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "Use Left/Right or Tab to choose an action. Press Enter to confirm.",
                Style::default().fg(MUTED),
            )),
            Line::from(""),
            dialog_actions(self.delete_dialog_choice, "Remove", "Cancel"),
        ])
        .block(panel_block("Confirmation").style(Style::default().bg(PANEL)))
        .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, popup_area.inner(Margin::new(0, 0)));
    }

    fn draw_install_confirm_modal(&self, frame: &mut Frame) {
        let popup_area = centered_rect(64, 28, frame.area());
        frame.render_widget(Clear, popup_area);

        let filtered = self.filtered_search_entries();
        let selected = filtered
            .get(self.search_index)
            .or_else(|| filtered.first());

        let lines = if let Some(model) = selected {
            let action_label = "Install";
            vec![
                Line::from(Span::styled(
                    format!("{action_label} model"),
                    Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled("Name: ", Style::default().fg(MUTED)),
                    Span::styled(model.name.as_str(), Style::default().fg(TEXT)),
                ]),
                Line::from(vec![
                    Span::styled("Provider: ", Style::default().fg(MUTED)),
                    Span::styled(model.provider.as_str(), Style::default().fg(TEXT)),
                ]),
                Line::from(vec![
                    Span::styled("Size: ", Style::default().fg(MUTED)),
                    Span::styled(model.size.as_str(), Style::default().fg(TEXT)),
                ]),
                Line::from(vec![
                    Span::styled("Status: ", Style::default().fg(MUTED)),
                    Span::styled(
                        if model.installed {
                            "Already installed"
                        } else {
                            "Available"
                        },
                        Style::default().fg(if model.installed { SUCCESS } else { TEXT }),
                    ),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    model.notes.as_str(),
                    Style::default().fg(MUTED),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    format!("Use Left/Right or Tab to choose an action. Press Enter to {action_label}."),
                    Style::default().fg(MUTED),
                )),
                Line::from(""),
                dialog_actions(self.install_dialog_choice, action_label, "Cancel"),
            ]
        } else {
            vec![
                Line::from(Span::styled("No model selected.", Style::default().fg(MUTED))),
                Line::from(""),
                Line::from(Span::styled(
                    "Press Esc to close this dialog.",
                    Style::default().fg(ACCENT),
                )),
            ]
        };

        let paragraph = Paragraph::new(lines)
            .block(panel_block("Install Confirmation").style(Style::default().bg(PANEL)))
            .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, popup_area);
    }

    fn draw_install_progress_modal(&self, frame: &mut Frame) {
        let popup_area = centered_rect(58, 22, frame.area());
        frame.render_widget(Clear, popup_area);
        let transfer_label = match &self.pending_action {
            Some(PendingAction::Install { .. }) => "Install Progress",
            _ => "Transfer Progress",
        };
        frame.render_widget(
            panel_block(transfer_label).style(Style::default().bg(PANEL)),
            popup_area,
        );

        let inner = popup_area.inner(Margin::new(2, 1));
        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(2),
                Constraint::Length(1),
                Constraint::Length(1),
            ])
            .split(inner);

        let percent = self.install_progress_percent.unwrap_or(0);
        let title = Paragraph::new(format!("Progress: {percent}%"))
            .style(Style::default().fg(ACCENT).add_modifier(Modifier::BOLD));
        frame.render_widget(title, layout[0]);

        let gauge = Gauge::default()
            .ratio((percent as f64 / 100.0).clamp(0.0, 1.0))
            .label(format!("{percent}%"))
            .gauge_style(Style::default().fg(ACCENT).bg(PANEL_ALT).add_modifier(Modifier::BOLD))
            .style(Style::default().bg(PANEL));
        frame.render_widget(gauge, layout[1]);

        let status = Paragraph::new(
            self.last_install_message
                .as_deref()
                .unwrap_or("Installing model..."),
        )
        .style(Style::default().fg(TEXT));
        frame.render_widget(status, layout[2]);

        let hint = Paragraph::new("Press Esc to cancel the current transfer.")
            .style(Style::default().fg(MUTED));
        frame.render_widget(hint, layout[3]);
    }

    fn draw_runtime_help_modal(&self, frame: &mut Frame) {
        let popup_area = centered_rect(62, 26, frame.area());
        frame.render_widget(Clear, popup_area);

        let mut lines = vec![Line::from(Span::styled(
            self.runtime_help_title.as_str(),
            Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
        ))];

        for line in &self.runtime_help_lines {
            lines.push(Line::from(Span::styled(
                line.as_str(),
                Style::default().fg(if line.starts_with("1.") || line.starts_with("2.") {
                    TEXT
                } else {
                    MUTED
                }),
            )));
        }

        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "Press Enter or Esc to close.",
            Style::default().fg(MUTED),
        )));

        let paragraph = Paragraph::new(lines)
            .block(panel_block("Runtime Help").style(Style::default().bg(PANEL)))
            .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, popup_area);
    }

    fn draw_exit_confirm_modal(&self, frame: &mut Frame) {
        let popup_area = centered_rect(64, 24, frame.area());
        frame.render_widget(Clear, popup_area);

        let lines = vec![
            Line::from(Span::styled(
                "Close LLMConsole",
                Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "Ollama is available on this machine.",
                Style::default().fg(TEXT),
            )),
            Line::from(Span::styled(
                "You can close just the app, or close the app and stop Ollama to free resources.",
                Style::default().fg(MUTED),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "Use Left/Right or Tab to choose an action. Press Enter to confirm.",
                Style::default().fg(MUTED),
            )),
            Line::from(""),
            exit_actions(self.exit_dialog_choice),
        ];

        let paragraph = Paragraph::new(lines)
            .block(panel_block("Exit").style(Style::default().bg(PANEL)))
            .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, popup_area);
    }

    fn open_runtime_help(&mut self, title: &str, lines: Vec<String>) {
        self.runtime_help_title = title.to_string();
        self.runtime_help_lines = lines;
        self.show_runtime_help = true;
        self.status = title.to_string();
    }
}

struct TableStateCompat(ratatui::widgets::TableState);

impl TableStateCompat {
    fn default(selected: usize) -> Self {
        let mut state = ratatui::widgets::TableState::default();
        state.select(Some(selected));
        Self(state)
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

fn panel_block<'a>(title: &'a str) -> Block<'a> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(PANEL).fg(TEXT))
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
        ))
}

fn focus_block<'a>(title: &'a str, active: bool) -> Block<'a> {
    let border = if active { Color::Black } else { BORDER };
    let title_style = if active {
        Style::default()
            .fg(ACTIVE_FG)
            .bg(ACTIVE_BG)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(TEXT).add_modifier(Modifier::BOLD)
    };
    let panel_bg = if active { PANEL_ALT } else { PANEL };

    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border))
        .style(Style::default().bg(panel_bg).fg(TEXT))
        .title(Span::styled(format!(" {title} "), title_style))
}

fn dialog_actions(selected: DialogChoice, confirm_label: &str, cancel_label: &str) -> Line<'static> {
    let confirm_style = if selected == DialogChoice::Confirm {
        Style::default().fg(ACTIVE_FG).bg(ACTIVE_BG).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(TEXT)
    };
    let cancel_style = if selected == DialogChoice::Cancel {
        Style::default().fg(ACTIVE_FG).bg(ACTIVE_BG).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(TEXT)
    };

    Line::from(vec![
        Span::styled(format!(" {} ", confirm_label), confirm_style),
        Span::raw("   "),
        Span::styled(format!(" {} ", cancel_label), cancel_style),
    ])
}

fn exit_actions(selected: ExitChoice) -> Line<'static> {
    let app_only_style = if selected == ExitChoice::AppOnly {
        Style::default().fg(ACTIVE_FG).bg(ACTIVE_BG).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(TEXT)
    };
    let stop_ollama_style = if selected == ExitChoice::StopOllama {
        Style::default().fg(ACTIVE_FG).bg(ACTIVE_BG).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(TEXT)
    };

    Line::from(vec![
        Span::styled(" Exit Only ", app_only_style),
        Span::raw("   "),
        Span::styled(" Exit + Stop Ollama ", stop_ollama_style),
    ])
}

fn truncate_middle(value: &str, width: usize) -> String {
    let count = value.chars().count();
    if count <= width {
        return format!("{value:<width$}");
    }

    if width <= 3 {
        return "…".repeat(width);
    }

    let left = (width - 1) / 2;
    let right = width - 1 - left;
    let start = value.chars().take(left).collect::<String>();
    let end = value
        .chars()
        .rev()
        .take(right)
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>();
    format!("{start}…{end}")
}

fn extract_percent(value: &str) -> Option<u16> {
    value.split_whitespace().find_map(|part| {
        let trimmed = part.strip_suffix('%')?;
        trimmed.parse::<u16>().ok().filter(|percent| *percent <= 100)
    })
}

fn list_scroll_offset(selected: usize, visible_rows: usize) -> usize {
    if visible_rows == 0 || selected < visible_rows {
        0
    } else {
        selected + 1 - visible_rows
    }
}

fn build_scroll_indicator(total_lines: usize, visible_rows: usize, scroll: usize) -> Vec<Line<'static>> {
    if visible_rows == 0 {
        return Vec::new();
    }

    if total_lines <= visible_rows {
        return (0..visible_rows)
            .map(|idx| {
                let symbol = if idx == 0 || idx + 1 == visible_rows { " " } else { "│" };
                Line::from(Span::styled(symbol, Style::default().fg(MUTED)))
            })
            .collect();
    }

    let track_height = visible_rows.max(3);
    let max_scroll = total_lines.saturating_sub(visible_rows).max(1);
    let track_span = track_height.saturating_sub(2);
    let thumb_position = if track_span <= 1 {
        1
    } else {
        1 + ((scroll.min(max_scroll) * (track_span - 1)) / max_scroll)
    };

    let has_more_above = scroll > 0;
    let has_more_below = scroll < max_scroll;

    (0..track_height)
        .map(|idx| {
            let symbol = if idx == 0 {
                if has_more_above { "▲" } else { " " }
            } else if idx + 1 == track_height {
                if has_more_below { "▼" } else { " " }
            } else if idx == thumb_position {
                "█"
            } else {
                "│"
            };
            Line::from(Span::styled(symbol, Style::default().fg(if symbol == "█" { TEXT } else { MUTED })))
        })
        .collect()
}
