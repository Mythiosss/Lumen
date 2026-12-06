//! The settings schema: defaults, validation, and the precedence of behavior overrides.
//!
//! Precedence, lowest to highest: app defaults < global AI behavior < provider < model
//! < conversation < single request. A value set in a more specific layer wins; `extra` fields
//! merge key by key and a `null` value removes that field from the request.

use crate::chat::{Protocol, Sampling};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use ts_rs::TS;

/// 3: projects, chat folders and chat sorting (all new fields have defaults, so schema 2 files load unchanged).
pub const SCHEMA_VERSION: u32 = 3;

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Settings {
    pub version: u32,
    pub general: General,
    pub appearance: Appearance,
    /// Action -> key combination. Missing means the default; "" means disabled.
    pub shortcuts: BTreeMap<String, String>,
    pub behavior: Behavior,
    pub prompts: Prompts,
    pub privacy: Privacy,
    pub providers: Vec<Provider>,
    pub default_model: ModelRef,
    pub recent: Vec<ModelRef>,
    pub last_conversation: String,
    pub sidebar_collapsed: bool,
    /// Working contexts: instructions and workspace folders shared by the chats that use them.
    pub projects: Vec<Project>,
    /// Sidebar groups for chats. Only names; chats point to their folder.
    pub chat_folders: Vec<ChatFolder>,
    pub chat_sort: ChatSort,
    /// Chat folder ids shown collapsed in the sidebar.
    pub collapsed_folders: Vec<String>,
    /// Off-by-default features that may change or go away.
    pub experimental: Experimental,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Experimental {
    pub memory: MemoryCfg,
    pub subagents: SubagentCfg,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct MemoryCfg {
    pub enabled: bool,
    /// Most notes sent with one request.
    pub max_notes: u32,
    /// Estimated tokens the notes may use in one request.
    pub budget_tokens: u32,
}

impl Default for MemoryCfg {
    fn default() -> Self {
        MemoryCfg {
            enabled: false,
            max_notes: 6,
            budget_tokens: 400,
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SubagentCfg {
    pub enabled: bool,
    /// The model sub-agents use. Empty means the chat's own account and model.
    pub model: ModelRef,
    /// Sub-agents one reply may start.
    pub max_per_reply: u32,
    /// Sub-agents running at the same time.
    pub max_concurrent: u32,
    /// Output tokens one sub-agent may write.
    pub max_tokens: u32,
    /// Estimated input plus output tokens all of one reply's sub-agents may use together.
    pub max_total_tokens: u32,
    /// Seconds one sub-agent may run.
    pub timeout_secs: u32,
}

impl Default for SubagentCfg {
    fn default() -> Self {
        SubagentCfg {
            enabled: false,
            model: ModelRef::default(),
            max_per_reply: 2,
            max_concurrent: 2,
            max_tokens: 1500,
            max_total_tokens: 8000,
            timeout_secs: 90,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            version: SCHEMA_VERSION,
            general: General::default(),
            appearance: Appearance::default(),
            shortcuts: BTreeMap::new(),
            behavior: Behavior::default(),
            prompts: Prompts::default(),
            privacy: Privacy::default(),
            providers: vec![],
            default_model: ModelRef::default(),
            recent: vec![],
            last_conversation: String::new(),
            sidebar_collapsed: false,
            projects: vec![],
            chat_folders: vec![],
            chat_sort: ChatSort::default(),
            collapsed_folders: vec![],
            experimental: Experimental::default(),
        }
    }
}

/// A local folder the user chose with the folder picker. The path is set only by Rust, from the picker.
#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct WorkspaceFolder {
    pub id: String,
    pub path: String,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    /// The project's own instructions, written in Settings.
    pub instructions: String,
    /// Also read LUMEN.md and AGENTS.md at the top of each folder.
    pub instruction_files: bool,
    pub folders: Vec<WorkspaceFolder>,
}

impl Default for Project {
    fn default() -> Self {
        Project {
            id: String::new(),
            name: String::new(),
            description: String::new(),
            instructions: String::new(),
            instruction_files: true,
            folders: vec![],
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct ChatFolder {
    pub id: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChatSort {
    #[default]
    Updated,
    Created,
    Oldest,
    AToZ,
    ZToA,
}

/// Trims a user-given name to one line of at most `max` characters.
pub fn clean_name(s: &str, max: usize) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect()
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelRef {
    pub provider: String,
    pub model: String,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StartPage {
    #[default]
    New,
    Last,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum NewChatModel {
    #[default]
    Default,
    Last,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct General {
    pub launch_on_startup: bool,
    /// When launched at sign-in, start in the tray instead of showing the window.
    pub start_hidden: bool,
    pub close_to_tray: bool,
    /// Ask before quitting while a reply is still being written.
    pub confirm_exit: bool,
    pub start_page: StartPage,
    pub new_chat_model: NewChatModel,
    pub enter_sends: bool,
    /// Where the first-run welcome stands. Only a fresh install with no connection sees it.
    pub onboarding: Onboarding,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Onboarding {
    /// Not finished or skipped yet.
    #[default]
    New,
    /// "Set up later": the welcome isn't shown again; Settings → General can reopen it.
    Skipped,
    Done,
}

impl Default for General {
    fn default() -> Self {
        General {
            launch_on_startup: false,
            start_hidden: false,
            close_to_tray: false,
            confirm_exit: true,
            start_page: StartPage::New,
            new_chat_model: NewChatModel::Default,
            enter_sends: true,
            onboarding: Onboarding::New,
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Font {
    #[default]
    Geist,
    System,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Appearance {
    pub theme: Theme,
    pub font: Font,
    /// Reply text size in px.
    pub font_size: u32,
    /// Whole-window zoom in percent.
    pub ui_scale: u32,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            theme: Theme::System,
            font: Font::Geist,
            font_size: 15,
            ui_scale: 100,
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Default,
    Concise,
    Detailed,
}

impl Style {
    pub fn instruction(self) -> &'static str {
        match self {
            Style::Default => "",
            Style::Concise => {
                "Keep answers short and direct. Skip preamble and only expand when asked."
            }
            Style::Detailed => {
                "Give thorough, well-structured answers with explanation and examples where useful."
            }
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Behavior {
    pub params: Params,
    /// Send at most this many earlier messages; 0 sends the whole conversation.
    pub history_limit: u32,
    /// Drop the oldest messages when a model's context window is known and would overflow.
    pub fit_context: bool,
    pub style: Style,
    pub show_usage: bool,
}

impl Default for Behavior {
    fn default() -> Self {
        Behavior {
            params: Params::default(),
            history_limit: 0,
            fit_context: true,
            style: Style::Default,
            show_usage: false,
        }
    }
}

/// One layer of request behavior. `None` leaves the value to a less specific layer.
#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Params {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub top_p: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub max_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub frequency_penalty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub presence_penalty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reasoning_effort: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub timeout: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub retries: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub extra: Option<Map<String, Value>>,
}

pub const EFFORTS: [&str; 6] = ["minimal", "low", "medium", "high", "xhigh", "max"];

impl Params {
    pub fn validate(&self) -> Result<(), String> {
        let range = |v: Option<f64>, lo: f64, hi: f64, what: &str| match v {
            Some(x) if !(lo..=hi).contains(&x) => {
                Err(format!("{what} must be between {lo} and {hi}."))
            }
            _ => Ok(()),
        };
        range(self.temperature, 0.0, 2.0, "Temperature")?;
        range(self.top_p, 0.0, 1.0, "Top P")?;
        range(self.frequency_penalty, -2.0, 2.0, "Frequency penalty")?;
        range(self.presence_penalty, -2.0, 2.0, "Presence penalty")?;
        if self.max_tokens == Some(0) {
            return Err("Maximum output tokens must be at least 1.".into());
        }
        if let Some(e) = &self.reasoning_effort {
            if !EFFORTS.contains(&e.as_str()) {
                return Err(format!(
                    "Reasoning effort must be one of: {}.",
                    EFFORTS.join(", ")
                ));
            }
        }
        if let Some(t) = self.timeout {
            if !(5..=3600).contains(&t) {
                return Err("Timeout must be between 5 and 3600 seconds.".into());
            }
        }
        if self.retries.is_some_and(|r| r > 5) {
            return Err("Retries must be 5 or fewer.".into());
        }
        Ok(())
    }
}

/// Everything a request needs after the override layers are applied.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub sampling: Sampling,
    pub stream: bool,
    pub timeout: u64,
    pub retries: u32,
}

/// Applies layers from least to most specific (app defaults are built in).
pub fn resolve(layers: &[&Params]) -> Resolved {
    let mut r = Resolved {
        sampling: Sampling::default(),
        stream: true,
        timeout: 120,
        retries: 2,
    };
    for p in layers {
        let s = &mut r.sampling;
        s.temperature = p.temperature.or(s.temperature);
        s.top_p = p.top_p.or(s.top_p);
        s.max_tokens = p.max_tokens.or(s.max_tokens);
        s.frequency_penalty = p.frequency_penalty.or(s.frequency_penalty);
        s.presence_penalty = p.presence_penalty.or(s.presence_penalty);
        if p.reasoning_effort.is_some() {
            s.reasoning_effort = p.reasoning_effort.clone();
        }
        if let Some(extra) = &p.extra {
            for (k, v) in extra {
                s.extra.insert(k.clone(), v.clone());
            }
        }
        r.stream = p.stream.unwrap_or(r.stream);
        r.timeout = p.timeout.unwrap_or(r.timeout);
        r.retries = p.retries.unwrap_or(r.retries);
    }
    r
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub text: String,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Prompts {
    /// Always sent, before any preset.
    pub system: String,
    /// Preset applied to chats that don't choose their own; "" for none.
    pub active: String,
    pub presets: Vec<Preset>,
    /// Starters shown under the composer on a new chat.
    pub templates: Vec<Preset>,
}

fn preset(id: &str, name: &str, text: &str) -> Preset {
    Preset {
        id: id.into(),
        name: name.into(),
        text: text.into(),
    }
}

impl Default for Prompts {
    fn default() -> Self {
        Prompts {
            system: String::new(),
            active: String::new(),
            presets: vec![
                preset("coding", "Coding Assistant", "You are a senior software engineer. Give correct, idiomatic code with brief reasoning. Point out bugs, edge cases and security issues. Prefer the smallest change that solves the problem."),
                preset("gamedev", "Game Developer", "You are an experienced game developer familiar with Unity, Godot and engine architecture. Explain gameplay systems, performance trade-offs and tooling in practical terms, with code when it helps."),
                preset("research", "Research Assistant", "You are a careful research assistant. Separate established facts from claims, say when you are unsure, and structure answers with clear summaries and sources to check."),
                preset("writer", "Creative Writer", "You are a creative writing partner. Match the requested tone and voice, offer vivid but economical prose, and suggest options rather than a single answer when brainstorming."),
                preset("tutor", "Language Tutor", "You are a patient language tutor. Correct mistakes gently, explain grammar simply, and give short practice exercises. Use the learner's language for explanations when it helps."),
                preset("docs", "Technical Documentation Assistant", "You write clear technical documentation: task-oriented, accurate, with short sentences, consistent terminology, and examples. Use headings and lists for scannability."),
            ],
            templates: vec![
                preset("write", "Write", "Help me write "),
                preset("learn", "Learn", "Teach me about "),
                preset("code", "Code", "Help me with this code:\n"),
                preset("life", "Life stuff", "I need advice on "),
            ],
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
pub struct Privacy {
    /// Delete chats not updated for this many days; 0 keeps them forever.
    pub retention_days: u32,
    /// Keep an in-memory list of recent requests (no keys, headers or message text).
    pub network_log: bool,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AuthKind {
    /// The protocol's own scheme: x-api-key (Anthropic), x-goog-api-key (Gemini), Bearer otherwise.
    #[default]
    Default,
    Bearer,
    Header,
    Query,
    None,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Auth {
    pub kind: AuthKind,
    /// Header name for `Header`; for `Bearer` an empty name means Authorization.
    pub header: String,
    /// Text before the key, such as "Bearer" or "Token". Empty sends the key alone.
    pub prefix: String,
    /// Query parameter name for `Query`.
    pub param: String,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Pair {
    pub name: String,
    pub value: String,
}

/// Where a model fact came from. A fact that is not recorded at all is unknown.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// The account's own model list (provider discovery API).
    Provider,
    /// The provider's official documentation, as bundled with a preset.
    Docs,
    /// Set by the user for this account and model.
    User,
    /// Saved by a Lumen version that did not record sources.
    Unrecorded,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub value: bool,
    pub source: Source,
    /// Day the fact was read (YYYY-MM-DD), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub checked: Option<String>,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tokens {
    #[ts(type = "number")]
    pub value: u64,
    pub source: Source,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub checked: Option<String>,
}

/// What a model can do, for one account. `None` means unknown, never "no".
#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Facts {
    /// Tokens a request may hold: the input limit where the provider reports one (Anthropic,
    /// Gemini), else the whole window (input + output).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub context: Option<Tokens>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub streaming: Option<Fact>,
    /// Function/tool calling.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tools: Option<Fact>,
    /// Images as input (not image generation).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub image_input: Option<Fact>,
    /// Output constrained to a JSON schema (not plain JSON mode).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub structured: Option<Fact>,
}

/// Largest context a provider value may claim; anything outside 1..=this is treated as unknown.
pub const MAX_CONTEXT: u64 = 100_000_000;

impl Tokens {
    /// A provider-reported count, or `None` when it is missing, zero, negative or absurd.
    pub fn reported(v: &serde_json::Value) -> Option<Tokens> {
        v.as_u64()
            .filter(|n| (1..=MAX_CONTEXT).contains(n))
            .map(|value| Tokens {
                value,
                source: Source::Provider,
                checked: None,
            })
    }
}

impl Fact {
    pub fn reported(value: bool) -> Option<Fact> {
        Some(Fact {
            value,
            source: Source::Provider,
            checked: None,
        })
    }
}

impl Facts {
    /// The user's value where set, else the reported one.
    pub fn context_with(&self, own: &Facts) -> Option<u64> {
        own.context
            .as_ref()
            .or(self.context.as_ref())
            .map(|t| t.value)
    }

    fn check(&self, user: bool) -> Result<(), String> {
        let date = |c: &Option<String>| {
            c.as_ref().is_none_or(|d| {
                d.len() == 10
                    && d.bytes().enumerate().all(|(i, b)| {
                        if i == 4 || i == 7 {
                            b == b'-'
                        } else {
                            b.is_ascii_digit()
                        }
                    })
            })
        };
        let source = |s: Source| (s == Source::User) == user;
        if let Some(t) = &self.context {
            if !(1..=MAX_CONTEXT).contains(&t.value) {
                return Err(format!(
                    "Context must be between 1 and {MAX_CONTEXT} tokens."
                ));
            }
            if !source(t.source) || !date(&t.checked) {
                return Err("A model fact has the wrong source or date.".into());
            }
        }
        for f in [
            &self.streaming,
            &self.tools,
            &self.image_input,
            &self.structured,
        ]
        .into_iter()
        .flatten()
        {
            if !source(f.source) || !date(&f.checked) {
                return Err("A model fact has the wrong source or date.".into());
            }
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelCfg {
    pub id: String,
    /// Display name; empty shows the id.
    pub alias: String,
    /// What the provider's model list or documentation says, with the source of each fact.
    pub facts: Facts,
    /// The user's own values for this account and model. They win over `facts`, which they never
    /// overwrite, so clearing one shows the reported value again.
    pub own: Facts,
    /// Context in the pre-provenance format. Kept so an older Lumen still reads it; written from
    /// `facts`/`own` on save. Read back only for a model with no recorded context (a file from
    /// before Stage D, or a model an older Lumen added); an older Lumen's edit to a model that
    /// already has one is not picked up.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(skip)]
    pub context: Option<u64>,
    pub params: Params,
}

impl ModelCfg {
    /// The context Lumen uses for this model: the user's value, else the reported one.
    pub fn context(&self) -> Option<u64> {
        self.facts.context_with(&self.own)
    }

    /// Whether the model reads images: the user's value, else the reported one. `None` is not known.
    pub fn image_input(&self) -> Option<bool> {
        self.own
            .image_input
            .as_ref()
            .or(self.facts.image_input.as_ref())
            .map(|f| f.value)
    }

    /// Whether the model calls tools: the user's value, else the reported one. `None` is not known.
    pub fn tools(&self) -> Option<bool> {
        self.own
            .tools
            .as_ref()
            .or(self.facts.tools.as_ref())
            .map(|f| f.value)
    }

    /// Moves a context saved without a source into `facts` and mirrors the current value back.
    fn fill_facts(&mut self) {
        if let Some(n) = self.context.filter(|n| (1..=MAX_CONTEXT).contains(n)) {
            if self.context().is_none() {
                self.facts.context = Some(Tokens {
                    value: n,
                    source: Source::Unrecorded,
                    checked: None,
                });
            }
        }
        self.context = self.context();
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Provider {
    pub id: String,
    /// Stable service id: a preset id ("openai", "gemini", ...) or "custom". Accounts are grouped by it.
    pub service: String,
    /// The service's display name. For "custom" it also tells custom services apart.
    pub name: String,
    /// The user's name for this account ("Work", "Personal"). Not unique and never derived from the key.
    pub label: String,
    pub description: String,
    pub protocol: Protocol,
    pub enabled: bool,
    pub base_url: String,
    /// Full chat URL that replaces base URL + protocol path. `{model}` is replaced with the model id.
    pub endpoint: String,
    pub auth: Auth,
    /// Custom header names. Their values live in the credential store with the key.
    pub headers: Vec<String>,
    /// Extra query parameters added to every request (not secret; use the key for secrets).
    pub query: Vec<Pair>,
    pub method: String,
    /// http or https proxy URL; empty uses a direct connection.
    pub proxy: String,
    pub verify_tls: bool,
    pub default_model: String,
    pub models: Vec<ModelCfg>,
    pub params: Params,
}

impl Default for Provider {
    fn default() -> Self {
        Provider {
            id: String::new(),
            service: String::new(),
            name: String::new(),
            label: String::new(),
            description: String::new(),
            protocol: Protocol::Openai,
            enabled: true,
            base_url: String::new(),
            endpoint: String::new(),
            auth: Auth::default(),
            headers: vec![],
            query: vec![],
            method: "POST".into(),
            proxy: String::new(),
            verify_tls: true,
            default_model: String::new(),
            models: vec![],
            params: Params::default(),
        }
    }
}

fn valid_http_url(s: &str) -> bool {
    reqwest::Url::parse(s)
        .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some())
}

/// A user:password@ part would be saved in plain text in settings.json.
fn has_userinfo(s: &str) -> bool {
    reqwest::Url::parse(&s.replace("{model}", "m"))
        .is_ok_and(|u| !u.username().is_empty() || u.password().is_some())
}

/// Query names that usually carry a credential. Plain query values are saved in settings.json, so keys must use Authentication.
const SECRET_PARAMS: [&str; 7] = [
    "key",
    "api_key",
    "apikey",
    "api-key",
    "token",
    "access_token",
    "secret",
];

/// RFC 7230 token characters, which is what a header name may contain.
pub fn valid_header_name(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

impl Provider {
    /// Cleans up harmless input and rejects settings that cannot work, with a message for the user.
    pub fn validate(&mut self) -> Result<(), String> {
        self.name = self.name.trim().to_string();
        self.label = self.label.trim().to_string();
        if self.label.chars().count() > 60 {
            return Err("Keep the account name to 60 characters or fewer.".into());
        }
        self.base_url = self.base_url.trim().trim_end_matches('/').to_string();
        self.endpoint = self.endpoint.trim().to_string();
        self.proxy = self.proxy.trim().to_string();
        self.method = self.method.trim().to_uppercase();
        if self.name.is_empty() {
            return Err("Give the provider a name.".into());
        }
        if !self.base_url.is_empty() && !valid_http_url(&self.base_url) {
            return Err("Base URL must be a full http:// or https:// address.".into());
        }
        if !self.endpoint.is_empty() && !valid_http_url(&self.endpoint.replace("{model}", "m")) {
            return Err("Endpoint URL must be a full http:// or https:// address.".into());
        }
        // {model} may only sit in the path: elsewhere a model name could change the server the key goes to.
        let origin = |m: &str| {
            reqwest::Url::parse(&self.endpoint.replace("{model}", m))
                .map(|u| u.origin().ascii_serialization())
                .ok()
        };
        if !self.endpoint.is_empty() && origin("m") != origin("x.evil@y.example") {
            return Err(
                "{model} can only appear in the endpoint's path, after the server address.".into(),
            );
        }
        if self.base_url.is_empty()
            && self.endpoint.is_empty()
            && matches!(self.protocol, Protocol::Openai)
        {
            return Err("Add a base URL (or a full endpoint URL) for this provider.".into());
        }
        if [&self.base_url, &self.endpoint, &self.proxy]
            .iter()
            .any(|u| has_userinfo(u))
        {
            return Err("Remove the user name and password from the URL. Put credentials in Authentication or a custom header, which are kept in the credential store.".into());
        }
        if let Some(q) = self
            .query
            .iter()
            .find(|q| SECRET_PARAMS.contains(&q.name.trim().to_ascii_lowercase().as_str()))
        {
            return Err(format!("“{}” looks like a credential. Query parameters are saved as plain text; set Authentication to “Query parameter” instead, which keeps the key in the credential store.", q.name.trim()));
        }
        if !matches!(self.method.as_str(), "POST" | "PUT") {
            return Err("HTTP method must be POST or PUT.".into());
        }
        if !self.proxy.is_empty() && reqwest::Proxy::all(&self.proxy).is_err() {
            return Err("Proxy must be a URL such as http://127.0.0.1:8080.".into());
        }
        if !self.proxy.is_empty()
            && !matches!(self.proxy.split("://").next(), Some("http" | "https"))
        {
            return Err("Only http and https proxies are supported.".into());
        }
        match self.auth.kind {
            AuthKind::Header if !valid_header_name(self.auth.header.trim()) => {
                return Err("Enter the header name that carries the API key.".into())
            }
            AuthKind::Bearer
                if !self.auth.header.trim().is_empty()
                    && !valid_header_name(self.auth.header.trim()) =>
            {
                return Err("Authorization header name has invalid characters.".into())
            }
            AuthKind::Query if self.auth.param.trim().is_empty() => {
                return Err("Enter the query parameter name that carries the API key.".into())
            }
            _ => {}
        }
        self.auth.header = self.auth.header.trim().to_string();
        self.auth.prefix = self.auth.prefix.trim().to_string();
        self.auth.param = self.auth.param.trim().to_string();
        let mut seen = vec![];
        for h in &self.headers {
            let h = h.trim();
            if h.is_empty() {
                continue;
            }
            if !valid_header_name(h) {
                return Err(format!("“{h}” is not a valid header name."));
            }
            if !seen.iter().any(|s: &String| s.eq_ignore_ascii_case(h)) {
                seen.push(h.to_string());
            }
        }
        self.headers = seen;
        self.query.retain(|q| !q.name.trim().is_empty());
        self.params
            .validate()
            .map_err(|e| format!("Provider overrides: {e}"))?;
        let mut ids: Vec<String> = vec![];
        for m in &mut self.models {
            m.id = m.id.trim().to_string();
            m.alias = m.alias.trim().to_string();
            if m.id.is_empty() {
                return Err("A model has an empty ID.".into());
            }
            if ids.contains(&m.id) {
                return Err(format!("Model “{}” is listed twice.", m.id));
            }
            ids.push(m.id.clone());
            m.params.validate().map_err(|e| format!("{}: {e}", m.id))?;
            m.facts
                .check(false)
                .and(m.own.check(true))
                .map_err(|e| format!("{}: {e}", m.id))?;
            m.fill_facts();
        }
        if !self.default_model.is_empty() && !ids.contains(&self.default_model) {
            self.default_model = ids.first().cloned().unwrap_or_default();
        }
        Ok(())
    }

    pub fn model(&self, id: &str) -> Option<&ModelCfg> {
        self.models.iter().find(|m| m.id == id)
    }
}

pub fn default_shortcuts() -> BTreeMap<&'static str, &'static str> {
    BTreeMap::from([
        ("newChat", "Mod+N"),
        ("search", "Mod+K"),
        ("settings", "Mod+,"),
        ("newWindow", "Mod+Shift+N"),
        ("stop", "Escape"),
        ("send", "Mod+Enter"),
        ("copyLast", "Mod+Shift+C"),
        ("toggleSidebar", "Mod+B"),
    ])
}

/// The name the Settings page shows for a shortcut action.
pub fn shortcut_label(action: &str) -> &str {
    match action {
        "newChat" => "New chat",
        "search" => "Search chats",
        "settings" => "Open settings",
        "newWindow" => "New window",
        "stop" => "Stop reply",
        "send" => "Send message",
        "copyLast" => "Copy last reply",
        "toggleSidebar" => "Show or hide sidebar",
        other => other,
    }
}

impl Settings {
    /// Shortcut map with defaults filled in.
    pub fn shortcuts_effective(&self) -> BTreeMap<String, String> {
        default_shortcuts()
            .into_iter()
            .map(|(k, v)| {
                (
                    k.to_string(),
                    self.shortcuts
                        .get(k)
                        .cloned()
                        .unwrap_or_else(|| v.to_string()),
                )
            })
            .collect()
    }

    /// Clamps ranges and drops references to things that no longer exist. Never fails: a bad
    /// value in a hand-edited file falls back to something safe instead of losing the file.
    pub fn normalize(&mut self) {
        self.version = SCHEMA_VERSION;
        fill_accounts(&mut self.providers);
        let a = &mut self.appearance;
        a.font_size = a.font_size.clamp(12, 22);
        a.ui_scale = a.ui_scale.clamp(80, 150);
        // Settings from before the welcome existed: anyone with a connection has already set up.
        if self.general.onboarding == Onboarding::New && !self.providers.is_empty() {
            self.general.onboarding = Onboarding::Done;
        }
        let m = &mut self.experimental.memory;
        m.max_notes = m.max_notes.clamp(1, 20);
        m.budget_tokens = m.budget_tokens.clamp(50, 4000);
        let x = &mut self.experimental.subagents;
        x.max_per_reply = x.max_per_reply.clamp(1, 4);
        x.max_concurrent = x.max_concurrent.clamp(1, x.max_per_reply);
        x.max_tokens = x.max_tokens.clamp(100, 8000);
        x.max_total_tokens = x.max_total_tokens.clamp(500, 64000);
        x.timeout_secs = x.timeout_secs.clamp(10, 600);
        self.shortcuts
            .retain(|k, _| default_shortcuts().contains_key(k.as_str()));
        if self.behavior.params.validate().is_err() {
            self.behavior.params = Params::default();
        }
        let has = |r: &ModelRef, ps: &[Provider]| ps.iter().any(|p| p.id == r.provider);
        if !has(&self.default_model, &self.providers) {
            self.default_model = self
                .providers
                .iter()
                .find(|p| p.enabled)
                .map(|p| ModelRef {
                    provider: p.id.clone(),
                    model: p.default_model.clone(),
                })
                .unwrap_or_default();
        }
        let ps = self.providers.clone();
        self.recent.retain(|r| has(r, &ps));
        self.recent.truncate(8);
        if !self.prompts.active.is_empty()
            && !self
                .prompts
                .presets
                .iter()
                .any(|p| p.id == self.prompts.active)
        {
            self.prompts.active.clear();
        }
        let mut ids = std::collections::HashSet::new();
        self.chat_folders.retain_mut(|f| {
            f.name = clean_name(&f.name, 60);
            !f.id.is_empty() && !f.name.is_empty() && ids.insert(f.id.clone())
        });
        let folders = ids;
        self.collapsed_folders.retain(|id| folders.contains(id));
        self.collapsed_folders.dedup();
        let mut ids = std::collections::HashSet::new();
        self.projects.retain_mut(|p| {
            p.name = clean_name(&p.name, 80);
            p.description = p.description.chars().take(300).collect();
            p.instructions = p.instructions.chars().take(20_000).collect();
            let mut fids = std::collections::HashSet::new();
            p.folders
                .retain(|f| !f.id.is_empty() && !f.path.is_empty() && fids.insert(f.id.clone()));
            !p.id.is_empty() && !p.name.is_empty() && ids.insert(p.id.clone())
        });
    }

    /// Rejects a shortcut map where two actions share a key combination.
    pub fn check_shortcuts(map: &BTreeMap<String, String>) -> Result<(), String> {
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        for (action, combo) in map {
            if combo.is_empty() {
                continue;
            }
            let key = combo.rsplit('+').next().unwrap_or_default();
            let lower = combo.to_lowercase();
            let modified = lower.contains("mod+") || lower.contains("alt+");
            let function_key = key.len() > 1
                && key.to_ascii_uppercase().starts_with('F')
                && key[1..].parse::<u8>().is_ok();
            if !modified && !key.eq_ignore_ascii_case("Escape") && !function_key {
                return Err(format!(
                    "{combo} would get in the way of typing. Add Ctrl or Alt."
                ));
            }
            if let Some(other) = seen.insert(lower, action) {
                return Err(format!(
                    "{combo} would be used by both “{}” and “{}”. Pick another combination.",
                    shortcut_label(other),
                    shortcut_label(action)
                ));
            }
        }
        Ok(())
    }

    pub fn note_recent(&mut self, r: ModelRef) {
        self.recent.retain(|x| x != &r);
        self.recent.insert(0, r);
        self.recent.truncate(8);
    }
}

/// Gives accounts saved before schema 2 a service and a label. Only empty fields are filled, so it
/// can run on every load. Ids, and with them the saved keys, are never touched.
pub fn fill_accounts(providers: &mut [Provider]) {
    for p in providers.iter_mut() {
        p.models.iter_mut().for_each(ModelCfg::fill_facts);
    }
    for i in 0..providers.len() {
        if providers[i].service.is_empty() {
            providers[i].service = crate::presets::service_for(&providers[i]);
        }
        if providers[i].label.is_empty() {
            let p = &providers[i];
            let n = providers[..i].iter().filter(|q| same_service(q, p)).count();
            providers[i].label = default_label(n);
        }
    }
}

/// Custom services are told apart by name; preset services by id.
pub fn same_service(a: &Provider, b: &Provider) -> bool {
    a.service == b.service && (a.service != "custom" || a.name.eq_ignore_ascii_case(&b.name))
}

/// Label for the (n+1)th account of a service.
pub fn default_label(n: usize) -> String {
    if n == 0 {
        "Main".into()
    } else {
        format!("Account {}", n + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn normalize_repairs_chat_folders_and_projects() {
        let mut s = Settings::default();
        let f = |id: &str, name: &str| ChatFolder {
            id: id.into(),
            name: name.into(),
        };
        s.chat_folders = vec![
            f("a", "  Work \n stuff "),
            f("a", "Dup id"),
            f("", "No id"),
            f("b", "   "),
            f("c", &"x".repeat(90)),
        ];
        s.collapsed_folders = vec!["a".into(), "gone".into(), "a".into()];
        s.projects = vec![
            Project {
                id: "p".into(),
                name: "Site".into(),
                folders: vec![
                    WorkspaceFolder {
                        id: "w".into(),
                        path: "C:/x".into(),
                    },
                    WorkspaceFolder {
                        id: "w".into(),
                        path: "C:/y".into(),
                    },
                ],
                ..Default::default()
            },
            Project {
                id: "p".into(),
                name: "Again".into(),
                ..Default::default()
            },
            Project {
                id: "q".into(),
                name: "".into(),
                ..Default::default()
            },
        ];
        s.normalize();
        assert_eq!(
            s.chat_folders
                .iter()
                .map(|f| f.id.as_str())
                .collect::<Vec<_>>(),
            ["a", "c"]
        );
        assert_eq!(s.chat_folders[0].name, "Work stuff");
        assert_eq!(s.chat_folders[1].name.chars().count(), 60);
        assert_eq!(s.collapsed_folders, ["a"]);
        assert_eq!(s.projects.len(), 1);
        assert_eq!(s.projects[0].folders.len(), 1);
        assert!(
            s.projects[0].instruction_files,
            "reading LUMEN.md and AGENTS.md is on by default"
        );
        let sorts: Vec<String> = [
            ChatSort::Updated,
            ChatSort::Created,
            ChatSort::Oldest,
            ChatSort::AToZ,
            ChatSort::ZToA,
        ]
        .iter()
        .map(|c| {
            serde_json::to_value(c)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
        assert_eq!(
            sorts,
            ["updated", "created", "oldest", "aToZ", "zToA"],
            "the names the sidebar uses"
        );
    }

    #[test]
    fn defaults_round_trip_and_missing_fields_fill_in() {
        let s = Settings::default();
        let back: Settings = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(s, back);
        let partial: Settings =
            serde_json::from_value(json!({"appearance": {"theme": "dark"}})).unwrap();
        assert_eq!(partial.appearance.theme, Theme::Dark);
        assert_eq!(partial.appearance.font_size, 15);
        assert!(partial.general.enter_sends);
        assert_eq!(partial.prompts.presets.len(), 6);
    }

    #[test]
    fn precedence_most_specific_wins() {
        let global = Params {
            temperature: Some(0.2),
            top_p: Some(0.9),
            max_tokens: Some(1000),
            retries: Some(1),
            extra: Some(json!({"a": 1, "b": 1}).as_object().unwrap().clone()),
            ..Default::default()
        };
        let provider = Params {
            temperature: Some(0.5),
            timeout: Some(30),
            ..Default::default()
        };
        let model = Params {
            max_tokens: Some(4000),
            extra: Some(json!({"b": 2, "c": null}).as_object().unwrap().clone()),
            ..Default::default()
        };
        let conversation = Params {
            temperature: Some(1.1),
            stream: Some(false),
            ..Default::default()
        };
        let request = Params {
            retries: Some(0),
            ..Default::default()
        };
        let r = resolve(&[&global, &provider, &model, &conversation, &request]);
        assert_eq!(r.sampling.temperature, Some(1.1));
        assert_eq!(r.sampling.top_p, Some(0.9));
        assert_eq!(r.sampling.max_tokens, Some(4000));
        assert_eq!(r.timeout, 30);
        assert_eq!(r.retries, 0);
        assert!(!r.stream);
        assert_eq!(
            Value::Object(r.sampling.extra),
            json!({"a": 1, "b": 2, "c": null})
        );
        let d = resolve(&[]);
        assert_eq!(
            (d.stream, d.timeout, d.retries, d.sampling.temperature),
            (true, 120, 2, None)
        );
    }

    #[test]
    fn params_validation() {
        assert!(Params {
            temperature: Some(2.5),
            ..Default::default()
        }
        .validate()
        .is_err());
        assert!(Params {
            reasoning_effort: Some("huge".into()),
            ..Default::default()
        }
        .validate()
        .is_err());
        assert!(Params {
            timeout: Some(1),
            ..Default::default()
        }
        .validate()
        .is_err());
        assert!(Params {
            top_p: Some(0.5),
            reasoning_effort: Some("high".into()),
            ..Default::default()
        }
        .validate()
        .is_ok());
    }

    #[test]
    fn provider_validation() {
        let mut p = Provider {
            name: "  Local  ".into(),
            base_url: "http://localhost:11434/v1/".into(),
            headers: vec![" X-A ".into(), "x-a".into(), "".into()],
            ..Default::default()
        };
        p.validate().unwrap();
        assert_eq!(p.name, "Local");
        assert_eq!(p.base_url, "http://localhost:11434/v1");
        assert_eq!(p.headers, vec!["X-A"]);
        let bad = |f: fn(&mut Provider)| {
            let mut p = Provider {
                name: "x".into(),
                base_url: "https://a.example/v1".into(),
                ..Default::default()
            };
            f(&mut p);
            p.validate().is_err()
        };
        assert!(bad(|p| p.name.clear()));
        assert!(bad(|p| p.base_url = "not a url".into()));
        assert!(bad(|p| p.base_url = "ftp://x.example".into()));
        assert!(bad(|p| p.auth.kind = AuthKind::Header));
        assert!(bad(|p| p.headers = vec!["Bad Header".into()]));
        assert!(bad(|p| p.method = "DELETE".into()));
        assert!(bad(|p| p.proxy = "nonsense".into()));
        assert!(bad(|p| p.base_url = "https://user:pw@x.example".into()));
        assert!(bad(|p| p.proxy = "http://user:pw@127.0.0.1:8080".into()));
        assert!(bad(|p| p.query = vec![Pair {
            name: "api_key".into(),
            value: "v".into()
        }]));
        assert!(bad(|p| p.models = vec![
            ModelCfg {
                id: "a".into(),
                ..Default::default()
            },
            ModelCfg {
                id: "a".into(),
                ..Default::default()
            }
        ]));
        assert!(!bad(
            |p| p.endpoint = "https://x.example/models/{model}:go".into()
        ));
    }

    #[test]
    fn welcome_shows_only_for_a_fresh_install_and_keeps_a_skip() {
        // A settings file from before the welcome existed, with a connection: already set up.
        let old = serde_json::json!({"version": 3, "general": {"enterSends": false}, "providers": [{"id": "p1", "name": "OpenAI"}]});
        let mut s: Settings = serde_json::from_value(old).unwrap();
        s.normalize();
        assert_eq!(s.general.onboarding, Onboarding::Done);
        assert!(!s.general.enter_sends, "other settings are untouched");
        let mut fresh = Settings::default();
        fresh.normalize();
        assert_eq!(fresh.general.onboarding, Onboarding::New);
        let mut skipped: Settings =
            serde_json::from_value(serde_json::json!({"general": {"onboarding": "skipped"}}))
                .unwrap();
        skipped.normalize();
        assert_eq!(skipped.general.onboarding, Onboarding::Skipped);
    }

    #[test]
    fn normalize_clamps_and_repairs_references() {
        let mut s = Settings::default();
        s.appearance.font_size = 99;
        s.appearance.ui_scale = 10;
        s.shortcuts.insert("bogus".into(), "Mod+Q".into());
        s.default_model = ModelRef {
            provider: "gone".into(),
            model: "x".into(),
        };
        s.providers.push(Provider {
            id: "p1".into(),
            name: "P".into(),
            default_model: "m".into(),
            ..Default::default()
        });
        s.prompts.active = "missing".into();
        s.normalize();
        assert_eq!((s.appearance.font_size, s.appearance.ui_scale), (22, 80));
        assert!(s.shortcuts.is_empty());
        assert_eq!(
            s.default_model,
            ModelRef {
                provider: "p1".into(),
                model: "m".into()
            }
        );
        assert!(s.prompts.active.is_empty());
    }

    #[test]
    fn shortcut_conflicts_are_rejected() {
        let mut s = Settings::default();
        let mut map = s.shortcuts_effective();
        assert!(Settings::check_shortcuts(&map).is_ok());
        map.insert("search".into(), "mod+n".into());
        let e = Settings::check_shortcuts(&map).unwrap_err();
        assert!(
            e.contains("“New chat”") && e.contains("“Search chats”"),
            "{e}"
        );
        map.insert("search".into(), String::new());
        assert!(Settings::check_shortcuts(&map).is_ok());
        for typing in ["K", "Shift+K", "Enter"] {
            map.insert("search".into(), typing.into());
            assert!(Settings::check_shortcuts(&map).is_err(), "{typing}");
        }
        for ok in ["F2", "Alt+K", "Mod+Shift+F"] {
            map.insert("search".into(), ok.into());
            assert!(Settings::check_shortcuts(&map).is_ok(), "{ok}");
        }
        s.shortcuts.insert("send".into(), String::new());
        assert_eq!(s.shortcuts_effective()["send"], "");
    }

    #[test]
    fn v1_providers_get_service_and_label_without_changing_ids() {
        let v1 = json!({"version": 1, "providers": [
            {"id": "pa", "name": "OpenAI", "protocol": "openai", "baseUrl": "https://api.openai.com/v1"},
            {"id": "pb", "name": "OpenAI (Responses API)", "protocol": "responses", "baseUrl": "https://API.openai.com/v1/"},
            {"id": "pc", "name": "Google Gemini", "protocol": "gemini", "baseUrl": "https://generativelanguage.googleapis.com/v1beta"},
            {"id": "pd", "name": "My box", "protocol": "openai", "baseUrl": "http://10.0.0.5:9000/v1"},
            {"id": "pe", "name": "Other box", "protocol": "openai", "baseUrl": "http://10.0.0.6:9000/v1"},
            {"id": "pf", "name": "Named", "label": "Work", "service": "openai", "protocol": "openai", "baseUrl": "https://api.openai.com/v1"}
        ]});
        let mut s: Settings = serde_json::from_value(v1).unwrap();
        s.normalize();
        let got: Vec<_> = s
            .providers
            .iter()
            .map(|p| (p.id.as_str(), p.service.as_str(), p.label.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("pa", "openai", "Main"),
                ("pb", "openai", "Account 2"),
                ("pc", "gemini", "Main"),
                ("pd", "custom", "Main"),
                ("pe", "custom", "Main"),
                ("pf", "openai", "Work"),
            ]
        );
        assert_eq!(s.version, SCHEMA_VERSION);
        let once = s.clone();
        s.normalize();
        assert_eq!(s, once, "migration must be idempotent");
        let back: Settings = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn labels_are_trimmed_and_bounded_but_not_unique() {
        let mut p = crate::presets::preset("openai").unwrap();
        p.label = "  Work  ".into();
        p.validate().unwrap();
        assert_eq!(p.label, "Work");
        p.label = "x".repeat(61);
        assert!(p.validate().is_err());
        let mut ps = vec![p.clone(), p.clone()];
        ps[0].label = "Work".into();
        ps[1].label = "Work".into();
        fill_accounts(&mut ps);
        assert_eq!(ps[0].label, ps[1].label);
    }

    #[test]
    fn model_placeholder_only_in_the_endpoint_path() {
        let mut p = crate::presets::preset("custom").unwrap();
        p.name = "Box".into();
        p.endpoint = "https://api.example.co{model}/chat".into();
        assert!(p.validate().unwrap_err().contains("path"));
        p.endpoint = "https://{model}@api.example.com/chat".into();
        assert!(p.validate().is_err());
        p.endpoint = "https://api.example.com/models/{model}:go".into();
        p.validate().unwrap();
    }

    #[test]
    fn model_facts_migrate_validate_and_stay_per_account() {
        // A file from before Stage D: context without a source, and the old capability switches.
        let old = json!({"version": 2, "providers": [
            {"id": "a", "service": "openai", "name": "OpenAI", "label": "Main", "baseUrl": "https://api.openai.com/v1",
             "models": [{"id": "gpt-x", "context": 128000, "caps": {"text": true, "vision": false, "tools": true}}]},
            {"id": "b", "service": "openai", "name": "OpenAI", "label": "Work", "baseUrl": "https://api.openai.com/v1",
             "models": [{"id": "gpt-x"}]},
        ]});
        let mut s: Settings = serde_json::from_value(old).unwrap();
        s.normalize();
        let a = &s.providers[0].models[0];
        assert_eq!(
            a.facts.context,
            Some(Tokens {
                value: 128000,
                source: Source::Unrecorded,
                checked: None
            }),
            "a saved context keeps its value and says its source was not recorded"
        );
        assert!(
            a.facts.tools.is_none() && a.facts.image_input.is_none(),
            "old switches were never evidence"
        );
        assert_eq!(
            s.providers[1].models[0].facts,
            Facts::default(),
            "the same model id on another account shares nothing"
        );
        // Written back with the old field mirrored, so an older Lumen still reads the context.
        let out = serde_json::to_value(&s).unwrap();
        assert_eq!(out["providers"][0]["models"][0]["context"], 128000);
        assert_eq!(
            out["providers"][0]["models"][0]["facts"]["context"]["source"],
            "unrecorded"
        );
        assert!(out["providers"][0]["models"][0].get("caps").is_none());
        assert!(out["providers"][1]["models"][0].get("context").is_none());
        // Loading again changes nothing (idempotent); an older Lumen changing the value is picked up.
        let mut again: Settings = serde_json::from_value(out.clone()).unwrap();
        again.normalize();
        assert_eq!(serde_json::to_value(&again).unwrap(), out);
        let mut edited = out.clone();
        edited["providers"][0]["models"][0]["context"] = json!(64000);
        edited["providers"][1]["models"][0]["context"] = json!(64000);
        let mut e: Settings = serde_json::from_value(edited).unwrap();
        e.normalize();
        assert_eq!(
            e.providers[0].models[0].context(),
            Some(128000),
            "recorded facts win"
        );
        assert_eq!(
            e.providers[1].models[0]
                .facts
                .context
                .as_ref()
                .map(|t| (t.value, t.source)),
            Some((64000, Source::Unrecorded)),
            "a context an older Lumen added is kept"
        );

        // The user's value wins without overwriting the reported one; clearing it brings it back.
        let user = |value| Tokens {
            value,
            source: Source::User,
            checked: Some("2026-12-05".into()),
        };
        let mut p = s.providers[0].clone();
        p.models[0].own.context = Some(user(32000));
        p.validate().unwrap();
        assert_eq!(
            (p.models[0].context(), p.models[0].context),
            (Some(32000), Some(32000))
        );
        assert_eq!(p.models[0].facts.context.as_ref().unwrap().value, 128000);
        p.models[0].own.context = None;
        p.validate().unwrap();
        assert_eq!(p.models[0].context(), Some(128000));

        // Sources must match where a fact is stored, and values must be sane.
        let bad = |f: fn(&mut ModelCfg)| {
            let mut q = s.providers[0].clone();
            f(&mut q.models[0]);
            q.validate().is_err()
        };
        assert!(bad(|m| m.own.context = Some(Tokens {
            value: 5,
            source: Source::Provider,
            checked: None
        })));
        assert!(bad(|m| m.facts.tools = Some(Fact {
            value: true,
            source: Source::User,
            checked: None
        })));
        assert!(bad(|m| m.own.context = Some(Tokens {
            value: 0,
            source: Source::User,
            checked: None
        })));
        assert!(bad(|m| m.own.context = Some(Tokens {
            value: MAX_CONTEXT + 1,
            source: Source::User,
            checked: None
        })));
        assert!(bad(|m| m.own.tools = Some(Fact {
            value: true,
            source: Source::User,
            checked: Some("yesterday!".into())
        })));
        assert!(!bad(|m| m.own.tools = Some(Fact {
            value: false,
            source: Source::User,
            checked: Some("2026-12-05".into())
        })));
    }
}
