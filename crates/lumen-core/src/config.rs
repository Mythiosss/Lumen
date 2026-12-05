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

pub const SCHEMA_VERSION: u32 = 1;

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
        }
    }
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

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Caps {
    pub text: bool,
    pub vision: bool,
    pub image_input: bool,
    pub tools: bool,
    pub structured: bool,
    pub reasoning: bool,
    pub audio_input: bool,
    pub audio_output: bool,
    pub file_input: bool,
}

impl Default for Caps {
    fn default() -> Self {
        Caps {
            text: true,
            vision: false,
            image_input: false,
            tools: false,
            structured: false,
            reasoning: false,
            audio_input: false,
            audio_output: false,
            file_input: false,
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelCfg {
    pub id: String,
    /// Display name; empty shows the id.
    pub alias: String,
    /// Context window in tokens, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub context: Option<u64>,
    pub caps: Caps,
    pub params: Params,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Provider {
    pub id: String,
    pub name: String,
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
            name: String::new(),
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
        let a = &mut self.appearance;
        a.font_size = a.font_size.clamp(12, 22);
        a.ui_scale = a.ui_scale.clamp(80, 150);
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
}
