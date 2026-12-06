//! Commands the UI calls. They validate input, update the store, apply side effects (autostart,
//! tray, network log) and tell every window what changed.

use crate::confirm::{self, Ask};
use lumen_core::adapters::ModelInfo;
use lumen_core::agents;
use lumen_core::api::{
    self, About, Bootstrap, Credentials, DataInfo, FileInfo, ProviderSaved, ProvidersChanged,
    SettingsView, Tone,
};
use lumen_core::chat::{ChatRequest, Message, Part, Role};
use lumen_core::config::{ModelRef, Params, Provider, Settings};
use lumen_core::engine;
use lumen_core::memory;
use lumen_core::net::{self, now_ms, Conn, Step};
use lumen_core::presets;
use lumen_core::secrets::{self, CredentialStore, Secret, SecretInput};
use lumen_core::store::{self, Conversation, Store};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;

pub struct AppState {
    pub store: Mutex<Store>,
    pub running: Mutex<HashMap<String, oneshot::Sender<()>>>,
    pub creds: Box<dyn CredentialStore>,
    pub pending: Mutex<crate::context::Pending>,
    pub cache: std::sync::Arc<lumen_core::workspace::Cache>,
}

type Res<T> = Result<T, String>;

/// Tells every window something changed so they can refresh; `source` skips the sender.
pub fn changed(app: &AppHandle, source: &str, what: &str) {
    let _ = app.emit("lumen:changed", json!({"what": what, "source": source}));
}

fn credentials(creds: &dyn CredentialStore, settings: &Settings) -> Credentials {
    secrets::states(creds, &settings.providers)
}

fn settings_view(s: &Settings) -> SettingsView {
    SettingsView::of(s)
}

#[tauri::command]
pub fn bootstrap(state: State<AppState>) -> Bootstrap {
    let st = state.store.lock().unwrap();
    Bootstrap {
        settings: settings_view(&st.settings),
        conversations: st.convs.clone(),
        credentials: credentials(state.creds.as_ref(), &st.settings),
        presets: api::presets(),
        protocols: api::protocols(),
        notices: st.notices.clone(),
        os: std::env::consts::OS.into(),
    }
}

fn merge(base: &mut Value, patch: &Value) {
    match (base, patch) {
        (Value::Object(b), Value::Object(p)) => {
            for (k, v) in p {
                merge(b.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (b, p) => *b = p.clone(),
    }
}

fn apply_side_effects(app: &AppHandle, old: &Settings, new: &Settings) -> Res<()> {
    if old.general.launch_on_startup != new.general.launch_on_startup {
        let al = app.autolaunch();
        if new.general.launch_on_startup {
            al.enable()
        } else {
            al.disable()
        }
        .map_err(|e| format!("Could not change launch at sign-in: {e}"))?;
    }
    if old.general.close_to_tray != new.general.close_to_tray {
        crate::set_tray(app, new.general.close_to_tray)
            .map_err(|e| format!("Could not change the tray icon: {e}"))?;
    }
    if old.privacy.network_log != new.privacy.network_log {
        net::set_logging(new.privacy.network_log);
    }
    Ok(())
}

/// Auto-saved settings changes. `patch` is a partial settings object; providers have their own commands.
/// A shorter "delete chats not used for" period that would delete chats now is confirmed first; if the
/// person cancels, nothing changes and the current settings come back.
#[tauri::command]
pub async fn settings_update(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    patch: Value,
) -> Res<SettingsView> {
    if patch.get("providers").is_some() {
        return Err("Providers are changed with the provider editor.".into());
    }
    if patch.get("projects").is_some() {
        return Err("Projects are changed in Settings → Projects.".into());
    }
    let (new, expiring) = {
        let st = state.store.lock().unwrap();
        let mut v = serde_json::to_value(&st.settings).map_err(|e| e.to_string())?;
        merge(&mut v, &patch);
        let mut new: Settings =
            serde_json::from_value(v).map_err(|e| format!("That value isn't valid here ({e})."))?;
        new.behavior.params.validate()?;
        Settings::check_shortcuts(&new.shortcuts_effective())?;
        new.normalize();
        let days = new.privacy.retention_days;
        let expiring = if days != st.settings.privacy.retention_days {
            st.expired(days, now_ms())
        } else {
            0
        };
        (new, expiring)
    };
    let done = if expiring > 0 {
        let message = format!(
            "{expiring} {} not used for {} days will be deleted now. This can't be undone.",
            if expiring == 1 { "chat" } else { "chats" },
            new.privacy.retention_days
        );
        let ask = Ask {
            title: "Delete old chats",
            message: &message,
            ok: "Delete old chats",
            tone: Tone::Danger,
            wide: false,
        };
        match confirm::ask(&app, &window, ask).await {
            Some(done) => Some(done),
            None => return Ok(settings_view(&state.store.lock().unwrap().settings)),
        }
    } else {
        None
    };
    let r = (|| {
        let mut st = state.store.lock().unwrap();
        apply_side_effects(&app, &st.settings, &new)?;
        let retention_changed = new.privacy.retention_days != st.settings.privacy.retention_days;
        st.settings = new;
        st.save_settings()?;
        let folders: std::collections::HashSet<String> = st
            .settings
            .chat_folders
            .iter()
            .map(|f| f.id.clone())
            .collect();
        let mut orphaned = false;
        for c in st
            .convs
            .iter_mut()
            .filter(|c| !c.folder.is_empty() && !folders.contains(&c.folder))
        {
            // A deleted folder's chats move to Unfiled.
            c.folder.clear();
            orphaned = true;
        }
        if (retention_changed && st.apply_retention(now_ms()) > 0) || orphaned {
            st.save_convs()?;
            changed(&app, window.label(), "conversations");
        }
        changed(&app, window.label(), "settings");
        Ok(settings_view(&st.settings))
    })();
    match done {
        Some(done) => done.finish(r),
        None => r,
    }
}

/// Restores one section ("general", "appearance", "shortcuts", "behavior", "prompts", "privacy") or all of them.
/// Providers, models and credentials are never touched.
#[tauri::command]
pub fn settings_reset(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    section: Option<String>,
) -> Res<SettingsView> {
    let mut st = state.store.lock().unwrap();
    let d = Settings::default();
    let mut new = st.settings.clone();
    match section.as_deref() {
        Some("general") => new.general = d.general,
        Some("appearance") => new.appearance = d.appearance,
        Some("shortcuts") => new.shortcuts = d.shortcuts,
        Some("behavior") => new.behavior = d.behavior,
        Some("prompts") => new.prompts = d.prompts,
        Some("privacy") => new.privacy = d.privacy,
        None => {
            new.general = d.general;
            new.appearance = d.appearance;
            new.shortcuts = d.shortcuts;
            new.behavior = d.behavior;
            new.prompts = d.prompts;
            new.privacy = d.privacy;
        }
        Some(other) => return Err(format!("Unknown settings section “{other}”.")),
    }
    new.normalize();
    apply_side_effects(&app, &st.settings, &new)?;
    st.settings = new;
    st.save_settings()?;
    changed(&app, window.label(), "settings");
    Ok(settings_view(&st.settings))
}

pub(crate) fn new_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    format!(
        "{prefix}{:x}{:x}",
        now_ms(),
        N.fetch_add(1, Ordering::Relaxed)
    )
}

#[tauri::command]
pub fn preset_get(id: String) -> Res<Provider> {
    presets::preset(&id).ok_or_else(|| "Unknown preset.".into())
}

#[tauri::command]
pub fn provider_save(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    provider: Provider,
    secret: SecretInput,
) -> Res<ProviderSaved> {
    let mut p = provider;
    p.validate()?;
    let mut st = state.store.lock().unwrap();
    let is_new = p.id.is_empty() || !st.settings.providers.iter().any(|x| x.id == p.id);
    if p.id.is_empty() {
        p.id = new_id("p");
    }
    secrets::after_input(state.creds.as_ref(), &p, &secret)?.store(state.creds.as_ref(), &p.id)?;
    match st.settings.providers.iter_mut().find(|x| x.id == p.id) {
        Some(slot) => *slot = p.clone(),
        None => st.settings.providers.push(p.clone()),
    }
    if is_new && st.settings.default_model.provider.is_empty() && p.enabled {
        st.settings.default_model = ModelRef {
            provider: p.id.clone(),
            model: p.default_model.clone(),
        };
    }
    st.settings.normalize();
    // normalize fills in a default account name, so return the account as stored.
    let p = st
        .settings
        .providers
        .iter()
        .find(|x| x.id == p.id)
        .cloned()
        .unwrap_or(p);
    st.save_settings()?;
    changed(&app, window.label(), "settings");
    Ok(ProviderSaved {
        provider: p,
        settings: settings_view(&st.settings),
        credentials: credentials(state.creds.as_ref(), &st.settings),
    })
}

/// Ok(None) when the user cancels.
#[tauri::command]
pub async fn provider_delete(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    id: String,
) -> Res<Option<ProvidersChanged>> {
    let name = state
        .store
        .lock()
        .unwrap()
        .settings
        .providers
        .iter()
        .find(|p| p.id == id)
        .map(|p| format!("{} · {}", p.name, p.label))
        .unwrap_or_default();
    if name.is_empty() {
        return Err("That account no longer exists.".into());
    }
    let message = format!("Delete the account “{name}” and remove its saved key from the credential store? Other accounts keep their keys, and chats keep their messages.");
    let Some(done) = confirm::ask(
        &app,
        &window,
        Ask {
            title: "Delete account",
            message: &message,
            ok: "Delete account",
            tone: Tone::Danger,
            wide: false,
        },
    )
    .await
    else {
        return Ok(None);
    };
    let r = (|| {
        let mut st = state.store.lock().unwrap();
        // The key first: if that fails the account stays, instead of an account-less key staying behind.
        Secret::delete(state.creds.as_ref(), &id)?;
        st.settings.providers.retain(|p| p.id != id);
        st.settings.normalize();
        st.save_settings()?;
        changed(&app, window.label(), "settings");
        Ok(Some(ProvidersChanged {
            settings: settings_view(&st.settings),
            credentials: credentials(state.creds.as_ref(), &st.settings),
        }))
    })();
    done.finish(r)
}

#[tauri::command]
pub fn provider_duplicate(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    id: String,
) -> Res<ProviderSaved> {
    let mut st = state.store.lock().unwrap();
    let Some(mut copy) = st.settings.providers.iter().find(|p| p.id == id).cloned() else {
        return Err("That provider no longer exists.".into());
    };
    copy.id = new_id("p");
    copy.label = format!("{} (copy)", copy.label.chars().take(53).collect::<String>());
    // Accounts never share a key: the copy gets the settings only, and its own key is entered for it.
    st.settings.providers.push(copy.clone());
    st.save_settings()?;
    changed(&app, window.label(), "settings");
    Ok(ProviderSaved {
        provider: copy,
        settings: settings_view(&st.settings),
        credentials: credentials(state.creds.as_ref(), &st.settings),
    })
}

fn draft_conn_parts(
    state: &State<AppState>,
    mut provider: Provider,
    secret: &SecretInput,
) -> Res<(Provider, Secret, u64)> {
    provider.validate()?;
    let timeout = {
        let st = state.store.lock().unwrap();
        lumen_core::config::resolve(&[&st.settings.behavior.params, &provider.params]).timeout
    };
    let s = secrets::after_input(state.creds.as_ref(), &provider, secret)?;
    Ok((provider, s, timeout))
}

/// Works on the unsaved form, so a provider can be tested and browsed before it is saved.
#[tauri::command]
pub async fn models_fetch(
    state: State<'_, AppState>,
    provider: Provider,
    secret: SecretInput,
) -> Res<Vec<ModelInfo>> {
    let (p, s, timeout) = draft_conn_parts(&state, provider, &secret)?;
    Conn::new(&p, &s, timeout, 0).models().await
}

#[tauri::command]
pub async fn provider_test(
    state: State<'_, AppState>,
    provider: Provider,
    secret: SecretInput,
    model: String,
) -> Res<Vec<Step>> {
    let (p, s, timeout) = match draft_conn_parts(&state, provider, &secret) {
        Ok(x) => x,
        Err(e) => {
            return Ok(vec![Step {
                id: "config",
                label: "Configuration",
                status: "fail",
                detail: e,
                ms: None,
                http: None,
            }])
        }
    };
    Ok(Conn::new(&p, &s, timeout, 0).test(model.trim()).await)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn chat_send(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    conv_id: String,
    text: String,
    retry: bool,
    provider: String,
    model: String,
    files: Option<Vec<String>>,
    project: Option<String>,
    folder: Option<String>,
    dirs: Option<Vec<String>>,
) -> Res<Value> {
    let file_ids = files.unwrap_or_default();
    if text.trim().is_empty() && file_ids.is_empty() {
        return Ok(json!({"error": "Type a message first."}));
    }
    let (p, mut history, conv, settings, images, window_size) = {
        let st = state.store.lock().unwrap();
        let Some(p) = st
            .settings
            .providers
            .iter()
            .find(|x| x.id == provider && x.enabled)
            .cloned()
        else {
            return Ok(
                json!({"error": "This model's provider is missing or turned off. Pick another model, or add a provider in Settings."}),
            );
        };
        if model.trim().is_empty() {
            return Ok(json!({"error": "Choose a model first."}));
        }
        let conv = st
            .convs
            .iter()
            .find(|c| c.id == conv_id)
            .cloned()
            .unwrap_or_default();
        // A chat only changes account through the model menu (chat_update), never by a send.
        if !conv.provider.is_empty() && conv.provider != provider {
            return Ok(
                json!({"error": "This chat uses another account. Choose the account in the model menu first."}),
            );
        }
        let mut conv = conv;
        if st.convs.iter().all(|c| c.id != conv_id) {
            // A new chat: the project, sidebar folder and workspace folders chosen before the first message.
            conv.project = project
                .filter(|id| st.settings.projects.iter().any(|p| &p.id == id))
                .unwrap_or_default();
            conv.folder = folder
                .filter(|id| st.settings.chat_folders.iter().any(|f| &f.id == id))
                .unwrap_or_default();
        }
        let mut history = conv.messages.clone();
        let mut known = vec![];
        if retry {
            // Retry replaces the last exchange; the stored chat is only changed if the new reply succeeds.
            let cut = history.len().saturating_sub(2);
            known = history[cut..]
                .iter()
                .flat_map(|m| m.files.clone())
                .collect();
            history.truncate(cut);
        }
        let mut msg = Message::user(&text);
        msg.files = match crate::context::take_files(&state, &file_ids, &known) {
            Ok(f) => f,
            Err(e) => return Ok(json!({"error": e})),
        };
        history.push(msg);
        let cfg = p.model(&model);
        let images = cfg.and_then(|m| m.image_input());
        let window_size = cfg.and_then(|m| m.context());
        (p, history, conv, st.settings.clone(), images, window_size)
    };
    let mut conv = conv;
    if !state
        .store
        .lock()
        .unwrap()
        .convs
        .iter()
        .any(|c| c.id == conv_id)
    {
        conv.workspaces = crate::context::take_dirs(&state, &dirs.unwrap_or_default());
    }
    let data = state.store.lock().unwrap().dir.clone();
    let mut request = history.clone();
    let mut notes = match engine::attach(&data, &mut request, images) {
        Ok(n) => n,
        Err(e) => return Ok(json!({"error": e})),
    };
    let mut sources = vec![];
    let folders: Vec<_> = if conv.workspace_off {
        vec![]
    } else {
        crate::context::folders_for(&settings, &conv.project, &conv.workspaces)
            .into_iter()
            .map(|(_, f)| f)
            .collect()
    };
    let mut block = String::new();
    if !folders.is_empty() {
        // shortcut: a fifth of the window at ~3 characters per token, between 8k and 60k characters.
        let budget = window_size.map_or(24_000, |w| (w as usize * 3 / 5).clamp(8_000, 60_000));
        let read = engine::project_of(&settings, &conv).is_none_or(|p| p.instruction_files);
        let (b, s, n) =
            crate::context::gather(state.cache.clone(), folders, read, text.clone(), budget).await;
        block = b;
        sources = s;
        notes.extend(n);
    }
    // Experimental Memory: only notes relevant to this message, from this chat's scope, within budget.
    let picked = settings.experimental.memory.enabled.then(|| {
        let m = &settings.experimental.memory;
        let st = state.store.lock().unwrap();
        memory::retrieve(
            &st.memories,
            &conv.project,
            &text,
            m.max_notes as usize,
            m.budget_tokens as u64,
        )
    });
    let remembered = picked.as_ref().map(|x| x.refs.clone()).unwrap_or_default();
    if let Some(x) = picked.filter(|x| !x.block.is_empty()) {
        block = x.block + &block;
    }
    engine::add_context(&mut request, &block);
    let has_data = engine::has_file_content(&history, &block);
    let mut prepared = engine::prepare(&settings, &p, &model, &conv, request, &Params::default());
    // Rules lead, in this order: data, memory, then the user's own instructions.
    let mut rules = vec![];
    if has_data {
        rules.push(engine::DATA_RULE);
    }
    if !remembered.is_empty() {
        rules.push(memory::MEMORY_RULE);
    }
    if !rules.is_empty() {
        rules.push(prepared.system.as_str());
        prepared.system = rules
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
    }
    // Experimental Sub-agents: offered only when the model is known to call tools.
    let delegate = crate::experimental::subagents_usable(&settings, &p, &model).is_ok();
    let tools = if delegate {
        vec![agents::tool()]
    } else {
        vec![]
    };
    if delegate {
        let rule = agents::primary_rule(&settings.experimental.subagents);
        prepared.system = [prepared.system.as_str(), rule.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
    }
    let secret = match secrets::for_request(state.creds.as_ref(), &p) {
        Ok(s) => s,
        Err(e) => return Ok(json!({"error": e})),
    };
    let conn = Conn::new(
        &p,
        &secret,
        prepared.resolved.timeout,
        prepared.resolved.retries,
    );
    let (tx, mut stop) = oneshot::channel();
    state.running.lock().unwrap().insert(conv_id.clone(), tx);
    let label = window.label().to_string();
    let emit = |delta: &str| {
        let _ = app.emit_to(
            label.as_str(),
            "chat:delta",
            json!({"convId": conv_id, "delta": delta}),
        );
    };
    let mut msgs = prepared.messages.clone();
    let mut runs: Vec<agents::AgentRun> = vec![];
    let mut earlier: Vec<Part> = vec![]; // text the user already saw in rounds before the last
    let mut usage = lumen_core::chat::Usage::default();
    let mut capped = false;
    let mut round = 0;
    let mut reply = loop {
        round += 1;
        let req = ChatRequest {
            tools: &tools,
            model: &model,
            system: &prepared.system,
            messages: &msgs,
            sampling: &prepared.resolved.sampling,
            stream: prepared.resolved.stream,
        };
        let r = match conn.chat(&req, &emit, &mut stop).await {
            Ok(Some(r)) => r,
            Ok(None) => {
                state.running.lock().unwrap().remove(&conv_id);
                return Ok(json!({"aborted": true}));
            }
            Err(e) => {
                state.running.lock().unwrap().remove(&conv_id);
                return Ok(json!({"error": e}));
            }
        };
        for (sum, n) in [
            (&mut usage.input, r.usage.input),
            (&mut usage.output, r.usage.output),
        ] {
            if let Some(n) = n {
                *sum = Some(sum.unwrap_or(0) + n);
            }
        }
        let calls = r.parts.iter().any(|x| matches!(x, Part::ToolCall { .. }));
        if !delegate || !calls {
            break r;
        }
        if round >= agents::MAX_ROUNDS {
            capped = true;
            break r;
        }
        let spent: u64 = runs
            .iter()
            .filter(|x| x.state != agents::AgentState::Refused)
            .map(|x| x.charged())
            .sum();
        let started = runs
            .iter()
            .filter(|x| x.state != agents::AgentState::Refused)
            .count();
        let mut new = agents::plan(
            &r.parts,
            &settings.experimental.subagents,
            &p.id,
            &model,
            started,
            spent,
        );
        let show = |now: &[agents::AgentRun]| {
            let all: Vec<_> = runs.iter().chain(now.iter()).cloned().collect();
            crate::experimental::agents_event(&app, &label, &conv_id, &all);
        };
        let done = crate::experimental::run_agents(
            &state, &settings, &p, &model, &mut new, &mut stop, &show,
        )
        .await;
        if !done {
            state.running.lock().unwrap().remove(&conv_id);
            return Ok(json!({"aborted": true}));
        }
        let mut results = agents::unknown_calls(&r.parts);
        results.extend(new.iter().map(|x| {
            let (content, is_error) = x.tool_result();
            Part::ToolResult {
                id: x.id.clone(),
                name: agents::TOOL_NAME.into(),
                content,
                is_error,
            }
        }));
        runs.extend(new);
        if !r.text().is_empty() {
            earlier.push(Part::Text {
                text: r.text() + "\n\n",
            });
            emit("\n\n");
        }
        msgs.push(Message {
            role: Role::Assistant,
            parts: r.parts,
            ..Default::default()
        });
        msgs.push(Message {
            role: Role::User,
            parts: results,
            ..Default::default()
        });
    };
    state.running.lock().unwrap().remove(&conv_id);
    if delegate {
        // Only what the user reads is kept: tool calls and results stay out of the saved chat.
        reply.parts.retain(|x| !matches!(x, Part::ToolCall { .. }));
        earlier.append(&mut reply.parts);
        reply.parts = earlier;
        reply.usage = usage;
    }
    if reply.parts.is_empty() {
        return Ok(
            json!({"error": format!("{}: the model returned an empty reply (stopped: {}). Try again or raise the output limit.", p.name, reply.stop.unwrap_or_default())}),
        );
    }
    let mut note = match reply.stop.as_deref() {
        Some("refusal") => "The model declined to answer this request.".to_string(),
        Some("max_tokens") => "The reply hit the output limit and was cut off.".to_string(),
        _ if prepared.dropped > 0 => format!(
            "{} earlier messages were left out to stay within the history and context limits.",
            prepared.dropped
        ),
        _ => String::new(),
    };
    if capped {
        notes.push("The model kept asking for sub-agents after the last allowed round, so its answer may be incomplete.".into());
    }
    for n in notes {
        if !note.is_empty() {
            note.push(' ');
        }
        note += &n;
    }
    history.push(Message {
        role: Role::Assistant,
        parts: reply.parts,
        model: Some(model.clone()),
        provider: Some(p.id.clone()),
        usage: Some(reply.usage),
        sources,
        memories: remembered.clone(),
        agents: runs,
        ..Default::default()
    });

    let mut st = state.store.lock().unwrap();
    {
        let mut pending = state.pending.lock().unwrap();
        for f in history.iter().flat_map(|m| m.files.iter()) {
            pending.files.remove(&f.id);
        }
    }
    let now = now_ms();
    let mut conv = match st.convs.iter().position(|c| c.id == conv_id) {
        Some(i) => st.convs.remove(i),
        None => Conversation {
            id: conv_id.clone(),
            title: match text.trim() {
                "" => history
                    .last()
                    .and_then(|m| m.files.first())
                    .map(|f| f.name.clone())
                    .unwrap_or_default(),
                t => t.to_string(),
            }
            .chars()
            .take(60)
            .collect(),
            created: now,
            ..conv
        },
    };
    conv.messages = history;
    conv.updated = now;
    if !remembered.is_empty() {
        for m in st
            .memories
            .iter_mut()
            .filter(|m| remembered.iter().any(|r| r.id == m.id))
        {
            m.used += 1;
            m.last_used = now;
        }
        st.save_memories()?;
    }
    conv.provider = p.id.clone();
    conv.model = model.clone();
    st.convs.insert(0, conv.clone());
    st.settings.note_recent(ModelRef {
        provider: p.id.clone(),
        model,
    });
    st.settings.last_conversation = conv_id;
    st.save_convs()?;
    st.save_settings()?;
    changed(&app, window.label(), "conversations");
    Ok(json!({"conv": conv, "note": note, "recent": st.settings.recent}))
}

#[tauri::command]
pub fn chat_stop(state: State<AppState>, conv_id: String) {
    if let Some(tx) = state.running.lock().unwrap().remove(&conv_id) {
        let _ = tx.send(());
    }
}

/// Changes a chat's title, model, behavior overrides or instructions.
#[tauri::command]
pub fn chat_update(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    id: String,
    patch: Value,
) -> Res<Value> {
    let mut st = state.store.lock().unwrap();
    let Some(i) = st.convs.iter().position(|c| c.id == id) else {
        return Err("That chat no longer exists.".into());
    };
    let mut v = serde_json::to_value(&st.convs[i]).map_err(|e| e.to_string())?;
    for k in ["id", "messages", "created", "updated", "workspaces"] {
        if patch.get(k).is_some() {
            return Err(format!("“{k}” can't be changed."));
        }
    }
    merge(&mut v, &patch);
    let mut c: Conversation =
        serde_json::from_value(v).map_err(|e| format!("That value isn't valid here ({e})."))?;
    c.params.validate()?;
    if !c.project.is_empty() && !st.settings.projects.iter().any(|p| p.id == c.project) {
        return Err("That project no longer exists.".into());
    }
    if !c.folder.is_empty() && !st.settings.chat_folders.iter().any(|f| f.id == c.folder) {
        return Err("That folder no longer exists.".into());
    }
    c.title = c.title.trim().chars().take(120).collect();
    if c.title.is_empty() {
        c.title = st.convs[i].title.clone();
    }
    st.convs[i] = c.clone();
    st.save_convs()?;
    changed(&app, window.label(), "conversations");
    Ok(json!(c))
}

/// Ok(false) when the person cancels.
#[tauri::command]
pub async fn chat_delete(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    id: String,
) -> Res<bool> {
    let title = state
        .store
        .lock()
        .unwrap()
        .convs
        .iter()
        .find(|c| c.id == id)
        .map(|c| c.title.clone());
    let Some(title) = title else {
        return Err("That chat no longer exists.".into());
    };
    let message = format!(
        "“{}” will be deleted permanently.",
        if title.is_empty() { "Untitled" } else { &title }
    );
    let Some(done) = confirm::ask(
        &app,
        &window,
        Ask {
            title: "Delete chat",
            message: &message,
            ok: "Delete chat",
            tone: Tone::Danger,
            wide: false,
        },
    )
    .await
    else {
        return Ok(false);
    };
    let r = (|| {
        let mut st = state.store.lock().unwrap();
        st.convs.retain(|c| c.id != id);
        st.save_convs()?;
        crate::context::collect_garbage(&st, &state.pending.lock().unwrap());
        changed(&app, window.label(), "conversations");
        Ok(true)
    })();
    done.finish(r)
}

/* Data & storage */

fn file_size(p: &std::path::Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

fn file_info(p: &std::path::Path) -> FileInfo {
    FileInfo {
        path: p.display().to_string(),
        size: file_size(p),
    }
}

#[tauri::command]
pub fn data_info(state: State<AppState>) -> DataInfo {
    let st = state.store.lock().unwrap();
    DataInfo {
        dir: st.dir.display().to_string(),
        settings_file: file_info(&st.settings_path()),
        conversations_file: file_info(&st.convs_path()),
        conversations: st.convs.len() as u32,
        messages: st.convs.iter().map(|c| c.messages.len()).sum::<usize>() as u32,
        schema_version: lumen_core::config::SCHEMA_VERSION,
        notices: st.notices.clone(),
        credentials: credentials(state.creds.as_ref(), &st.settings)
            .values()
            .filter(|c| c.has_key || !c.headers.is_empty())
            .count() as u32,
    }
}

async fn ask_save(
    app: &AppHandle,
    name: &str,
    filter: (&str, &[&str]),
) -> Option<std::path::PathBuf> {
    let (tx, rx) = oneshot::channel();
    app.dialog()
        .file()
        .set_file_name(name)
        .add_filter(filter.0, filter.1)
        .save_file(move |p| {
            let _ = tx.send(p);
        });
    rx.await.ok().flatten().and_then(|p| p.into_path().ok())
}

async fn ask_open(app: &AppHandle, title: &str) -> Option<std::path::PathBuf> {
    // Debug builds only: e2e/dialog.mjs names the file, because the native picker can't be driven without
    // OS keyboard input aimed at whatever window is in front. Release builds always show the picker.
    if cfg!(debug_assertions) {
        if let Ok(p) = std::env::var("LUMEN_E2E_PICK") {
            return Some(p.into());
        }
    }
    let (tx, rx) = oneshot::channel();
    app.dialog()
        .file()
        .set_title(title)
        .add_filter("Lumen file", &["json"])
        .pick_file(move |p| {
            let _ = tx.send(p);
        });
    rx.await.ok().flatten().and_then(|p| p.into_path().ok())
}

/// Saves chats (all, or the given ids) as JSON or Markdown. Ok(None) when the user cancels.
#[tauri::command]
pub async fn data_export(
    app: AppHandle,
    state: State<'_, AppState>,
    format: String,
    ids: Option<Vec<String>>,
) -> Res<Option<String>> {
    let convs: Vec<Conversation> = {
        let st = state.store.lock().unwrap();
        st.convs
            .iter()
            .filter(|c| ids.as_ref().is_none_or(|ids| ids.contains(&c.id)))
            .cloned()
            .collect()
    };
    if convs.is_empty() {
        return Err("There are no chats to export.".into());
    }
    let (bytes, name, filter): (Vec<u8>, &str, (&str, &[&str])) = if format == "markdown" {
        (
            store::export_markdown(&convs).into_bytes(),
            "lumen-chats.md",
            ("Markdown", &["md"]),
        )
    } else {
        (
            serde_json::to_vec_pretty(&store::export_json(&convs)).map_err(|e| e.to_string())?,
            "lumen-chats.json",
            ("JSON", &["json"]),
        )
    };
    let Some(path) = ask_save(&app, name, filter).await else {
        return Ok(None);
    };
    std::fs::write(&path, bytes).map_err(|e| format!("Could not save the file: {e}"))?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
pub async fn data_import(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Res<Option<usize>> {
    let Some(path) = ask_open(&app, "Import chats").await else {
        return Ok(None);
    };
    let v: Value = serde_json::from_slice(
        &std::fs::read(&path).map_err(|e| format!("Could not read the file: {e}"))?,
    )
    .map_err(|_| "This file is not valid JSON.".to_string())?;
    let mut st = state.store.lock().unwrap();
    let imported = store::import(&v, &st.convs)?;
    let n = imported.len();
    st.convs.extend(imported);
    st.convs.sort_by_key(|c| std::cmp::Reverse(c.updated));
    st.save_convs()?;
    changed(&app, window.label(), "conversations");
    Ok(Some(n))
}

#[tauri::command]
pub async fn data_backup(app: AppHandle, state: State<'_, AppState>) -> Res<Option<String>> {
    let bytes = {
        let st = state.store.lock().unwrap();
        serde_json::to_vec_pretty(&store::backup(&st.settings, &st.convs))
            .map_err(|e| e.to_string())?
    };
    let Some(path) = ask_save(&app, "lumen-backup.json", ("Lumen backup", &["json"])).await else {
        return Ok(None);
    };
    std::fs::write(&path, bytes).map_err(|e| format!("Could not save the backup: {e}"))?;
    Ok(Some(path.display().to_string()))
}

/// Replaces settings and chats with a backup. Saved credentials stay as they are.
#[tauri::command]
pub async fn data_restore(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Res<Option<Value>> {
    let Some(path) = ask_open(&app, "Choose a Lumen backup").await else {
        return Ok(None);
    };
    let v: Value = serde_json::from_slice(
        &std::fs::read(&path).map_err(|e| format!("Could not read the file: {e}"))?,
    )
    .map_err(|_| "This file is not valid JSON.".to_string())?;
    let (settings, convs) = store::restore(&v)?;
    let n = |count: usize, one: &str| format!("{count} {one}{}", if count == 1 { "" } else { "s" });
    let msg = format!(
        "Replace all settings and chats with this backup ({}, {})? Saved keys are used again only for providers whose address is unchanged.",
        n(convs.len(), "chat"),
        n(settings.providers.len(), "provider")
    );
    let Some(done) = confirm::ask(
        &app,
        &window,
        Ask {
            title: "Restore backup",
            message: &msg,
            ok: "Replace everything",
            tone: Tone::Danger,
            wide: true,
        },
    )
    .await
    else {
        return Ok(None);
    };
    let r = (|| {
        let mut st = state.store.lock().unwrap();
        apply_side_effects(&app, &st.settings, &settings)?;
        let gone: Vec<String> = st
            .settings
            .providers
            .iter()
            .filter(|p| !settings.providers.iter().any(|n| n.id == p.id))
            .map(|p| p.id.clone())
            .collect();
        st.settings = settings;
        st.convs = convs;
        st.save_settings()?;
        st.save_convs()?;
        // Accounts the backup doesn't have are gone, so their keys go too (none are left unlisted).
        for id in &gone {
            Secret::delete(state.creds.as_ref(), id)?;
        }
        changed(&app, window.label(), "all");
        Ok(Some(
            json!({"conversations": st.convs.len(), "providers": st.settings.providers.len()}),
        ))
    })();
    done.finish(r)
}

/// Ok(false) when the user cancels. Credentials are not touched.
#[tauri::command]
pub async fn data_clear_history(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Res<bool> {
    let Some(done) = confirm::ask(
        &app,
        &window,
        Ask {
            title: "Clear chat history",
            message: "Delete every chat? This can't be undone. Providers and saved keys stay.",
            ok: "Clear history",
            tone: Tone::Danger,
            wide: false,
        },
    )
    .await
    else {
        return Ok(false);
    };
    let r = (|| {
        let mut st = state.store.lock().unwrap();
        let old = std::mem::take(&mut st.convs);
        if let Err(e) = st.save_convs() {
            st.convs = old; // nothing changed on disk; keep it that way in memory too
            return Err(e);
        }
        st.settings.last_conversation.clear();
        st.save_settings()?;
        changed(&app, window.label(), "conversations");
        Ok(true)
    })();
    done.finish(r)
}

#[tauri::command]
pub fn data_clear_cache(window: WebviewWindow) -> Res<()> {
    window
        .clear_all_browsing_data()
        .map_err(|e| format!("Could not clear the cache: {e}"))
}

/// Removes every provider's saved key and header values; provider settings stay.
#[tauri::command]
pub async fn credentials_clear(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Res<Option<ProvidersChanged>> {
    let Some(done) = confirm::ask(&app, &window, Ask { title: "Remove saved keys", message: "Remove every provider's saved key and header values from the credential store? Provider settings and chats stay.", ok: "Remove keys", tone: Tone::Danger, wide: false }).await else {
        return Ok(None);
    };
    let r = (|| {
        let st = state.store.lock().unwrap();
        for p in &st.settings.providers {
            Secret::delete(state.creds.as_ref(), &p.id)?;
        }
        changed(&app, window.label(), "settings");
        Ok(Some(ProvidersChanged {
            settings: settings_view(&st.settings),
            credentials: credentials(state.creds.as_ref(), &st.settings),
        }))
    })();
    done.finish(r)
}

/// Deletes settings, chats and every saved credential, then starts fresh.
/// Ok(false) when the user cancels.
#[tauri::command]
pub async fn data_delete_all(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Res<bool> {
    let Some(done) = confirm::ask(
        &app,
        &window,
        Ask {
            title: "Delete all Lumen data",
            message:
                "Delete all settings, chats and saved keys, and start fresh? This can't be undone.",
            ok: "Delete everything",
            tone: Tone::Danger,
            wide: false,
        },
    )
    .await
    else {
        return Ok(false);
    };
    let r = (|| {
        let mut st = state.store.lock().unwrap();
        for p in &st.settings.providers {
            Secret::delete(state.creds.as_ref(), &p.id)?;
        }
        let fresh = Settings::default();
        apply_side_effects(&app, &st.settings, &fresh)?;
        for path in [st.settings_path(), st.convs_path(), st.memory_path()] {
            if path.exists() {
                std::fs::remove_file(&path)
                    .map_err(|e| format!("Could not delete {}: {e}", path.display()))?;
            }
        }
        let stored = lumen_core::files::dir(&st.dir);
        if stored.exists() {
            std::fs::remove_dir_all(&stored)
                .map_err(|e| format!("Could not delete {}: {e}", stored.display()))?;
        }
        *state.pending.lock().unwrap() = Default::default();
        st.settings = fresh;
        st.settings.normalize();
        st.convs.clear();
        st.memories.clear();
        st.notices.clear();
        changed(&app, window.label(), "all");
        Ok(true)
    })();
    done.finish(r)
}

#[tauri::command]
pub fn data_open_folder(state: State<AppState>) -> Res<()> {
    let dir = state.store.lock().unwrap().dir.clone();
    tauri_plugin_opener::open_path(dir, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn netlog_get() -> Vec<net::LogEntry> {
    net::log_entries()
}

#[tauri::command]
pub fn netlog_clear() {
    net::clear_log()
}

#[tauri::command]
pub fn about(app: AppHandle, state: State<AppState>) -> About {
    About {
        name: app.package_info().name.clone(),
        version: app.package_info().version.to_string(),
        profile: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
        .into(),
        target: env!("LUMEN_TARGET").into(),
        rustc: env!("LUMEN_RUSTC").into(),
        tauri: tauri::VERSION.into(),
        webview: tauri::webview_version().unwrap_or_default(),
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        data_dir: state.store.lock().unwrap().dir.display().to_string(),
    }
}

#[tauri::command]
pub fn window_new(app: AppHandle) -> Res<()> {
    crate::open_window(&app, &new_id("w")).map_err(|e| format!("Could not open a window: {e}"))
}

/// Closing the main window while a reply is being written (when "confirm exit" is on).
pub async fn confirm_quit(app: AppHandle, window: WebviewWindow) {
    let ask = Ask { title: "Quit Lumen", message: "A reply is still being written. Quitting stops it, and the unfinished reply is not saved.", ok: "Quit", tone: Tone::Warning, wide: false };
    if let Some(done) = confirm::ask(&app, &window, ask).await {
        let _ = done.finish(Ok(()));
        app.exit(0);
    }
}
