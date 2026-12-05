//! Commands the UI calls. They validate input, update the store, apply side effects (autostart,
//! tray, network log) and tell every window what changed.

use lumen_core::adapters::{self, ModelInfo};
use lumen_core::chat::{ChatRequest, Message, Protocol, Role};
use lumen_core::config::{ModelRef, Params, Provider, Settings};
use lumen_core::engine;
use lumen_core::net::{self, now_ms, Conn, Step};
use lumen_core::presets;
use lumen_core::secrets::{self, CredentialStore, Secret, SecretInput};
use lumen_core::store::{self, Conversation, Store};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tokio::sync::oneshot;

pub struct AppState {
    pub store: Mutex<Store>,
    pub running: Mutex<HashMap<String, oneshot::Sender<()>>>,
    pub creds: Box<dyn CredentialStore>,
}

type Res<T> = Result<T, String>;

/// Tells every window something changed so they can refresh; `source` skips the sender.
fn changed(app: &AppHandle, source: &str, what: &str) {
    let _ = app.emit("lumen:changed", json!({"what": what, "source": source}));
}

/// What the UI may know about saved credentials: whether they exist, never their values.
fn credentials(creds: &dyn CredentialStore, settings: &Settings) -> Value {
    let map: serde_json::Map<String, Value> = settings
        .providers
        .iter()
        .map(|p| {
            let s = Secret::load(creds, &p.id);
            (p.id.clone(), json!({"hasKey": !s.key.is_empty(), "headers": s.headers.keys().collect::<Vec<_>>(), "needsReentry": !s.usable_for(p)}))
        })
        .collect();
    Value::Object(map)
}

fn settings_view(s: &Settings) -> Value {
    let mut v = serde_json::to_value(s).unwrap_or_default();
    v["shortcutsEffective"] = json!(s.shortcuts_effective());
    v
}

#[tauri::command]
pub fn bootstrap(state: State<AppState>) -> Value {
    let st = state.store.lock().unwrap();
    let protocols: Vec<Value> = [Protocol::Openai, Protocol::Responses, Protocol::Anthropic, Protocol::Gemini]
        .into_iter()
        .map(|p| {
            let a = adapters::get(p);
            let (header, prefix) = a.default_auth();
            json!({"id": p, "label": p.label(), "supports": a.supports(), "defaultBase": a.default_base(), "defaultAuth": {"header": header, "prefix": prefix}})
        })
        .collect();
    json!({
        "settings": settings_view(&st.settings),
        "conversations": st.convs,
        "credentials": credentials(state.creds.as_ref(), &st.settings),
        "presets": presets::list().into_iter().map(|(id, name, description)| json!({"id": id, "name": name, "description": description})).collect::<Vec<_>>(),
        "protocols": protocols,
        "notices": st.notices,
        "os": std::env::consts::OS,
    })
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
#[tauri::command]
pub fn settings_update(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    patch: Value,
) -> Res<Value> {
    if patch.get("providers").is_some() {
        return Err("Providers are changed with the provider editor.".into());
    }
    let mut st = state.store.lock().unwrap();
    let mut v = serde_json::to_value(&st.settings).map_err(|e| e.to_string())?;
    merge(&mut v, &patch);
    let mut new: Settings =
        serde_json::from_value(v).map_err(|e| format!("That value isn't valid here ({e})."))?;
    new.behavior.params.validate()?;
    Settings::check_shortcuts(&new.shortcuts_effective())?;
    new.normalize();
    apply_side_effects(&app, &st.settings, &new)?;
    let retention_changed = new.privacy.retention_days != st.settings.privacy.retention_days;
    st.settings = new;
    st.save_settings()?;
    if retention_changed && st.apply_retention(now_ms()) > 0 {
        st.save_convs()?;
        changed(&app, window.label(), "conversations");
    }
    changed(&app, window.label(), "settings");
    Ok(settings_view(&st.settings))
}

/// Restores one section ("general", "appearance", "shortcuts", "behavior", "prompts", "privacy") or all of them.
/// Providers, models and credentials are never touched.
#[tauri::command]
pub fn settings_reset(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    section: Option<String>,
) -> Res<Value> {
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

/// Destructive actions are confirmed in a native dialog, which page script cannot click.
async fn confirm(app: &AppHandle, title: &str, message: &str, ok: &str) -> bool {
    // Debug builds only: lets the end-to-end test run without a person at the dialog.
    if cfg!(debug_assertions) && std::env::var("LUMEN_E2E_CONFIRM").is_ok_and(|v| v == "yes") {
        return true;
    }
    let (tx, rx) = oneshot::channel();
    app.dialog()
        .message(message)
        .title(title)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            ok.into(),
            "Cancel".into(),
        ))
        .show(move |yes| {
            let _ = tx.send(yes);
        });
    rx.await.unwrap_or(false)
}

fn new_id(prefix: &str) -> String {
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
) -> Res<Value> {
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
    st.save_settings()?;
    changed(&app, window.label(), "settings");
    Ok(
        json!({"provider": p, "settings": settings_view(&st.settings), "credentials": credentials(state.creds.as_ref(), &st.settings)}),
    )
}

/// Ok(None) when the user cancels.
#[tauri::command]
pub async fn provider_delete(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    id: String,
) -> Res<Option<Value>> {
    let name = state
        .store
        .lock()
        .unwrap()
        .settings
        .providers
        .iter()
        .find(|p| p.id == id)
        .map(|p| p.name.clone())
        .unwrap_or_default();
    if !confirm(&app, "Delete provider", &format!("Delete “{name}” and remove its saved key from the credential store? Chats keep their messages."), "Delete").await {
        return Ok(None);
    }
    let mut st = state.store.lock().unwrap();
    st.settings.providers.retain(|p| p.id != id);
    Secret::delete(state.creds.as_ref(), &id)?;
    st.settings.normalize();
    st.save_settings()?;
    changed(&app, window.label(), "settings");
    Ok(Some(
        json!({"settings": settings_view(&st.settings), "credentials": credentials(state.creds.as_ref(), &st.settings)}),
    ))
}

#[tauri::command]
pub fn provider_duplicate(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    id: String,
) -> Res<Value> {
    let mut st = state.store.lock().unwrap();
    let Some(mut copy) = st.settings.providers.iter().find(|p| p.id == id).cloned() else {
        return Err("That provider no longer exists.".into());
    };
    copy.id = new_id("p");
    copy.name = format!("{} (copy)", copy.name);
    Secret::load(state.creds.as_ref(), &id).store(state.creds.as_ref(), &copy.id)?;
    st.settings.providers.push(copy.clone());
    st.save_settings()?;
    changed(&app, window.label(), "settings");
    Ok(
        json!({"provider": copy, "settings": settings_view(&st.settings), "credentials": credentials(state.creds.as_ref(), &st.settings)}),
    )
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
) -> Res<Value> {
    if text.trim().is_empty() {
        return Ok(json!({"error": "Type a message first."}));
    }
    let (p, prepared, mut history) = {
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
        let mut history = conv.messages.clone();
        if retry {
            // Retry replaces the last exchange; the stored chat is only changed if the new reply succeeds.
            history.truncate(history.len().saturating_sub(2));
        }
        history.push(Message::user(&text));
        let prepared = engine::prepare(
            &st.settings,
            &p,
            &model,
            &conv,
            history.clone(),
            &Params::default(),
        );
        (p, prepared, history)
    };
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
    let req = ChatRequest {
        model: &model,
        system: &prepared.system,
        messages: &prepared.messages,
        sampling: &prepared.resolved.sampling,
        stream: prepared.resolved.stream,
    };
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
    let result = conn.chat(&req, &emit, &mut stop).await;
    state.running.lock().unwrap().remove(&conv_id);
    let reply = match result {
        Ok(Some(r)) => r,
        Ok(None) => return Ok(json!({"aborted": true})),
        Err(e) => return Ok(json!({"error": e})),
    };
    if reply.parts.is_empty() {
        return Ok(
            json!({"error": format!("{}: the model returned an empty reply (stopped: {}). Try again or raise the output limit.", p.name, reply.stop.unwrap_or_default())}),
        );
    }
    let note = match reply.stop.as_deref() {
        Some("refusal") => "The model declined to answer this request.".to_string(),
        Some("max_tokens") => "The reply hit the output limit and was cut off.".to_string(),
        _ if prepared.dropped > 0 => format!(
            "{} earlier messages were left out to stay within the history and context limits.",
            prepared.dropped
        ),
        _ => String::new(),
    };
    history.push(Message {
        role: Role::Assistant,
        parts: reply.parts,
        model: Some(model.clone()),
        provider: Some(p.id.clone()),
        usage: Some(reply.usage),
    });

    let mut st = state.store.lock().unwrap();
    let now = now_ms();
    let mut conv = match st.convs.iter().position(|c| c.id == conv_id) {
        Some(i) => st.convs.remove(i),
        None => Conversation {
            id: conv_id.clone(),
            title: text.trim().chars().take(60).collect(),
            created: now,
            ..Default::default()
        },
    };
    conv.messages = history;
    conv.updated = now;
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
    for k in ["id", "messages", "created", "updated"] {
        if patch.get(k).is_some() {
            return Err(format!("“{k}” can't be changed."));
        }
    }
    merge(&mut v, &patch);
    let mut c: Conversation =
        serde_json::from_value(v).map_err(|e| format!("That value isn't valid here ({e})."))?;
    c.params.validate()?;
    c.title = c.title.trim().chars().take(120).collect();
    if c.title.is_empty() {
        c.title = st.convs[i].title.clone();
    }
    st.convs[i] = c.clone();
    st.save_convs()?;
    changed(&app, window.label(), "conversations");
    Ok(json!(c))
}

#[tauri::command]
pub fn chat_delete(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    id: String,
) -> Res<()> {
    let mut st = state.store.lock().unwrap();
    st.convs.retain(|c| c.id != id);
    st.save_convs()?;
    changed(&app, window.label(), "conversations");
    Ok(())
}

/* Data & storage */

fn file_size(p: &std::path::Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

#[tauri::command]
pub fn data_info(app: AppHandle, state: State<AppState>) -> Value {
    let st = state.store.lock().unwrap();
    let cache = app.path().app_local_data_dir().ok();
    json!({
        "dir": st.dir,
        "settingsFile": {"path": st.settings_path(), "size": file_size(&st.settings_path())},
        "conversationsFile": {"path": st.convs_path(), "size": file_size(&st.convs_path())},
        "conversations": st.convs.len(),
        "messages": st.convs.iter().map(|c| c.messages.len()).sum::<usize>(),
        "schemaVersion": lumen_core::config::SCHEMA_VERSION,
        "notices": st.notices,
        "cacheDir": cache,
        "credentials": st.settings.providers.iter().filter(|p| !Secret::load(state.creds.as_ref(), &p.id).is_empty()).count(),
    })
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

async fn ask_open(app: &AppHandle) -> Option<std::path::PathBuf> {
    let (tx, rx) = oneshot::channel();
    app.dialog()
        .file()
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
    let Some(path) = ask_open(&app).await else {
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
    let Some(path) = ask_open(&app).await else {
        return Ok(None);
    };
    let v: Value = serde_json::from_slice(
        &std::fs::read(&path).map_err(|e| format!("Could not read the file: {e}"))?,
    )
    .map_err(|_| "This file is not valid JSON.".to_string())?;
    let (settings, convs) = store::restore(&v)?;
    let msg = format!("Replace all settings and chats with this backup ({} chats, {} providers)? Saved keys are used again only for providers whose address is unchanged.", convs.len(), settings.providers.len());
    if !confirm(&app, "Restore backup", &msg, "Replace").await {
        return Ok(None);
    }
    let mut st = state.store.lock().unwrap();
    apply_side_effects(&app, &st.settings, &settings)?;
    st.settings = settings;
    st.convs = convs;
    st.save_settings()?;
    st.save_convs()?;
    changed(&app, window.label(), "all");
    Ok(Some(
        json!({"conversations": st.convs.len(), "providers": st.settings.providers.len()}),
    ))
}

/// Ok(false) when the user cancels. Credentials are not touched.
#[tauri::command]
pub async fn data_clear_history(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Res<bool> {
    if !confirm(
        &app,
        "Clear chat history",
        "Delete every chat? This can't be undone. Providers and saved keys stay.",
        "Delete chats",
    )
    .await
    {
        return Ok(false);
    }
    let mut st = state.store.lock().unwrap();
    st.convs.clear();
    st.settings.last_conversation.clear();
    st.save_convs()?;
    st.save_settings()?;
    changed(&app, window.label(), "conversations");
    Ok(true)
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
) -> Res<Option<Value>> {
    if !confirm(&app, "Remove saved keys", "Remove every provider's saved key and header values from the credential store? Provider settings and chats stay.", "Remove keys").await {
        return Ok(None);
    }
    let st = state.store.lock().unwrap();
    for p in &st.settings.providers {
        Secret::delete(state.creds.as_ref(), &p.id)?;
    }
    changed(&app, window.label(), "settings");
    Ok(Some(credentials(state.creds.as_ref(), &st.settings)))
}

/// Deletes settings, chats and every saved credential, then starts fresh.
/// Ok(false) when the user cancels.
#[tauri::command]
pub async fn data_delete_all(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Res<bool> {
    if !confirm(
        &app,
        "Delete all Lumen data",
        "Delete all settings, chats and saved keys, and start fresh? This can't be undone.",
        "Delete everything",
    )
    .await
    {
        return Ok(false);
    }
    let mut st = state.store.lock().unwrap();
    for p in &st.settings.providers {
        Secret::delete(state.creds.as_ref(), &p.id)?;
    }
    let fresh = Settings::default();
    apply_side_effects(&app, &st.settings, &fresh)?;
    for path in [st.settings_path(), st.convs_path()] {
        if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|e| format!("Could not delete {}: {e}", path.display()))?;
        }
    }
    st.settings = fresh;
    st.settings.normalize();
    st.convs.clear();
    st.notices.clear();
    changed(&app, window.label(), "all");
    Ok(true)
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
pub fn about(app: AppHandle, state: State<AppState>) -> Value {
    json!({
        "name": app.package_info().name,
        "version": app.package_info().version.to_string(),
        "profile": if cfg!(debug_assertions) { "debug" } else { "release" },
        "target": env!("LUMEN_TARGET"),
        "rustc": env!("LUMEN_RUSTC"),
        "tauri": tauri::VERSION,
        "webview": tauri::webview_version().unwrap_or_default(),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "dataDir": state.store.lock().unwrap().dir,
    })
}

#[tauri::command]
pub fn window_new(app: AppHandle) -> Res<()> {
    crate::open_window(&app, &new_id("w")).map_err(|e| format!("Could not open a window: {e}"))
}

#[tauri::command]
pub fn app_quit(app: AppHandle) {
    app.exit(0);
}
