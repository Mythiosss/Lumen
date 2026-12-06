//! Experimental Memory commands and the Sub-agent runner. Both are off by default
//! (Settings → Experimental); see lumen_core::memory and lumen_core::agents for the rules.

use crate::commands::{changed, AppState};
use lumen_core::agents::{AgentRun, AgentState, AGENT_SYSTEM};
use lumen_core::chat::{ChatRequest, Message};
use lumen_core::config::{resolve, Params, Provider, Settings};
use lumen_core::memory::{self, Memory, Scope};
use lumen_core::net::{now_ms, Conn};
use lumen_core::secrets::{self, Secret};
use serde_json::json;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State, WebviewWindow};
use tokio::sync::oneshot;

type Res<T> = Result<T, String>;

/* Memory */

#[tauri::command]
pub fn memory_list(state: State<AppState>) -> Vec<Memory> {
    state.store.lock().unwrap().memories.clone()
}

/// Creates (empty id) or updates a note. The text is checked for credentials, including the
/// values actually saved in the credential store, and for duplicates in its scope.
#[tauri::command]
pub fn memory_save(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    memory: Memory,
) -> Res<Memory> {
    let mut m = memory;
    m.text = memory::validate(&m.text)?;
    let mut st = state.store.lock().unwrap();
    match m.scope {
        Scope::Global => m.project.clear(),
        Scope::Project if !st.settings.projects.iter().any(|p| p.id == m.project) => {
            return Err("That project no longer exists.".into())
        }
        Scope::Project => {}
    }
    for p in &st.settings.providers {
        let s = Secret::load(state.creds.as_ref(), &p.id);
        let values = std::iter::once(&s.key).chain(s.headers.values());
        if values
            .filter(|v| v.len() >= 8)
            .any(|v| m.text.contains(v.as_str()))
        {
            return Err(
                "This note contains one of your saved keys. Memory never stores credentials."
                    .into(),
            );
        }
    }
    if memory::duplicate(&st.memories, &m) {
        return Err("The same note is already saved there.".into());
    }
    let now = now_ms();
    match st
        .memories
        .iter_mut()
        .find(|x| !m.id.is_empty() && x.id == m.id)
    {
        Some(x) => {
            x.text = m.text;
            x.always = m.always;
            x.scope = m.scope;
            x.project = m.project;
            x.updated = now;
            m = x.clone();
        }
        None => {
            if st.memories.len() >= memory::MAX_NOTES {
                return Err(format!(
                    "Memory holds at most {} notes. Delete some first.",
                    memory::MAX_NOTES
                ));
            }
            m.id = crate::context::new_id();
            m.created = now;
            m.updated = now;
            m.used = 0;
            m.last_used = 0;
            st.memories.push(m.clone());
        }
    }
    st.save_memories()?;
    changed(&app, window.label(), "memory");
    Ok(m)
}

#[tauri::command]
pub fn memory_delete(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    id: String,
) -> Res<()> {
    let mut st = state.store.lock().unwrap();
    st.memories.retain(|m| m.id != id);
    st.save_memories()?;
    changed(&app, window.label(), "memory");
    Ok(())
}

/// Deletes every note in one scope (a project's when `project` is set). Returns how many.
#[tauri::command]
pub fn memory_clear(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    scope: Scope,
    project: String,
) -> Res<usize> {
    let mut st = state.store.lock().unwrap();
    let before = st.memories.len();
    st.memories
        .retain(|m| !(m.scope == scope && (scope == Scope::Global || m.project == project)));
    let n = before - st.memories.len();
    st.save_memories()?;
    changed(&app, window.label(), "memory");
    Ok(n)
}

/* Sub-agents */

/// Whether a chat's model may be offered the delegate tool, or why not.
pub fn subagents_usable(settings: &Settings, p: &Provider, model: &str) -> Result<(), String> {
    if !settings.experimental.subagents.enabled {
        return Err("Sub-agents are off.".into());
    }
    match p.model(model).and_then(|m| m.tools()) {
        Some(true) => Ok(()),
        Some(false) => Err(format!("{model} doesn't call tools, so it can't delegate.")),
        None => Err(format!(
            "It isn't known whether {model} calls tools. If it does, set Tool calling for it in Settings → Models."
        )),
    }
}

/// The account and model sub-agents use: the one chosen in Settings, else the chat's own. A chosen
/// account that is gone or off is an error; another account is never used in its place.
fn agent_model(
    settings: &Settings,
    chat: &Provider,
    chat_model: &str,
) -> Result<(Provider, String), String> {
    let r = &settings.experimental.subagents.model;
    if r.provider.is_empty() {
        return Ok((chat.clone(), chat_model.to_string()));
    }
    let p = settings
        .providers
        .iter()
        .find(|p| p.id == r.provider && p.enabled)
        .ok_or("The account chosen for sub-agents is missing or turned off. Choose another in Settings → Experimental.")?;
    let m = if r.model.is_empty() {
        p.default_model.clone()
    } else {
        r.model.clone()
    };
    if m.is_empty() {
        return Err(
            "No model is chosen for sub-agents. Choose one in Settings → Experimental.".into(),
        );
    }
    Ok((p.clone(), m))
}

/// Runs the queued runs (at most `max_concurrent` at once), each with its time limit, and reports
/// every change through `emit`. Returns false when the user stopped the reply: unfinished runs are
/// then marked cancelled and their requests dropped.
pub async fn run_agents(
    state: &AppState,
    settings: &Settings,
    chat: &Provider,
    chat_model: &str,
    runs: &mut Vec<AgentRun>,
    stop: &mut oneshot::Receiver<()>,
    emit: &(dyn Fn(&[AgentRun]) + Sync),
) -> bool {
    use futures_util::StreamExt;
    let cfg = &settings.experimental.subagents;
    let target = agent_model(settings, chat, chat_model)
        .and_then(|(p, m)| secrets::for_request(state.creds.as_ref(), &p).map(|s| (p, m, s)));
    let (p, model, secret) = match target {
        Ok(t) => t,
        Err(e) => {
            for r in runs.iter_mut().filter(|r| r.state == AgentState::Queued) {
                r.state = AgentState::Failed;
                r.error = e.clone();
            }
            emit(runs);
            return true;
        }
    };
    for r in runs.iter_mut().filter(|r| r.state == AgentState::Queued) {
        r.provider = p.id.clone();
        r.model = model.clone();
    }
    let none = Params::default();
    let resolved = resolve(&[
        &settings.behavior.params,
        &p.params,
        p.model(&model).map(|m| &m.params).unwrap_or(&none),
    ]);
    let mut sampling = resolved.sampling.clone();
    sampling.max_tokens = Some(cfg.max_tokens as u64);
    let conn = Conn::new(&p, &secret, resolved.timeout, resolved.retries);
    let stream = resolved.stream;
    let shared = Mutex::new(std::mem::take(runs));
    let show = || emit(&shared.lock().unwrap());
    let queued: Vec<(usize, String)> = shared
        .lock()
        .unwrap()
        .iter()
        .enumerate()
        .filter(|(_, r)| r.state == AgentState::Queued)
        .map(|(i, r)| (i, r.prompt()))
        .collect();
    show();
    let jobs = futures_util::stream::iter(queued.into_iter().map(|(i, prompt)| {
        let (conn, sampling, model, shared, show) = (&conn, &sampling, &model, &shared, &show);
        async move {
            shared.lock().unwrap()[i].state = AgentState::Running;
            show();
            let started = Instant::now();
            let msgs = [Message::user(&prompt)];
            let req = ChatRequest {
                tools: &[],
                model,
                system: AGENT_SYSTEM,
                messages: &msgs,
                sampling,
                stream,
            };
            // Only the outer select stops a run; this receiver never fires.
            let (_keep, mut never) = oneshot::channel();
            let out = tokio::time::timeout(
                Duration::from_secs(cfg.timeout_secs as u64),
                conn.chat(&req, &|_| {}, &mut never),
            )
            .await;
            let mut all = shared.lock().unwrap();
            let r = &mut all[i];
            r.ms = started.elapsed().as_millis() as u64;
            match out {
                Err(_) => {
                    r.state = AgentState::Failed;
                    r.error = format!("It ran past the {} second limit.", cfg.timeout_secs);
                }
                Ok(Err(e)) => {
                    r.state = AgentState::Failed;
                    r.error = e;
                }
                Ok(Ok(None)) => r.state = AgentState::Cancelled,
                Ok(Ok(Some(reply))) => {
                    r.usage = reply.usage.clone();
                    r.result = reply.text().trim().to_string();
                    if r.result.is_empty() {
                        r.state = AgentState::Failed;
                        r.error = "It returned an empty answer.".into();
                    } else {
                        r.state = AgentState::Completed;
                    }
                }
            }
            drop(all);
            show();
        }
    }))
    .buffer_unordered(cfg.max_concurrent.max(1) as usize)
    .collect::<Vec<()>>();
    let finished = tokio::select! {
        _ = jobs => true,
        _ = &mut *stop => false,
    };
    if !finished {
        for r in shared.lock().unwrap().iter_mut() {
            if matches!(r.state, AgentState::Queued | AgentState::Running) {
                r.state = AgentState::Cancelled;
            }
        }
        show();
    }
    *runs = shared.into_inner().unwrap();
    finished
}

/// Sends the runs' current state to the window showing the reply.
pub fn agents_event(app: &AppHandle, label: &str, conv_id: &str, runs: &[AgentRun]) {
    let _ = app.emit_to(
        label,
        "chat:agents",
        json!({"convId": conv_id, "agents": runs}),
    );
}
