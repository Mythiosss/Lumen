//! Attachments, projects and workspace folders. Every path comes from a native picker or a
//! drop on the window, both handled here in Rust; the UI only ever holds ids.

use crate::commands::{changed, AppState};
use crate::confirm::{self, Ask};
use lumen_core::api::{SettingsView, Tone};
use lumen_core::config::{clean_name, Project, Settings, WorkspaceFolder};
use lumen_core::files::{self, FileRef};
use lumen_core::store::Store;
use lumen_core::workspace::{self, Status};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;

type Res<T> = Result<T, String>;

/// Unsent composer files and folders, and files that failed so they can be retried.
#[derive(Default)]
pub struct Pending {
    pub files: HashMap<String, FileRef>,
    pub dirs: HashMap<String, WorkspaceFolder>,
    pub failed: HashMap<String, PathBuf>,
}

/// Unsent files stay this long before garbage collection may remove them.
pub const GRACE_MS: u64 = 24 * 60 * 60 * 1000;

pub(crate) fn new_id() -> String {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{:x}{n:x}", lumen_core::net::now_ms())
}

/// Removes stored files no chat refers to and the composer isn't holding.
pub fn collect_garbage(st: &Store, pending: &Pending) -> usize {
    let mut keep: HashSet<String> = st
        .convs
        .iter()
        .flat_map(|c| c.file_ids().map(String::from))
        .collect();
    keep.extend(pending.files.keys().cloned());
    files::collect_garbage(&st.dir, &keep, GRACE_MS)
}

/* Attachments */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attached {
    /// Set when the file was imported.
    pub file: Option<FileRef>,
    pub name: String,
    /// Why it couldn't be added; `retry` re-reads the same file.
    pub error: String,
    pub retry: String,
}

/// Copies each file into Lumen's data folder. The originals are only read.
pub async fn import_paths(app: &AppHandle, paths: Vec<PathBuf>) -> Vec<Attached> {
    let state = app.state::<AppState>();
    let data = state.store.lock().unwrap().dir.clone();
    let results = tauri::async_runtime::spawn_blocking(move || {
        paths
            .into_iter()
            .map(|p| (files::import(&data, &p), p))
            .collect::<Vec<_>>()
    })
    .await
    .unwrap_or_default();
    let mut pending = state.pending.lock().unwrap();
    results
        .into_iter()
        .map(|(r, path)| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            match r {
                Ok(f) => {
                    pending.files.insert(f.id.clone(), f.clone());
                    Attached {
                        file: Some(f),
                        name,
                        error: String::new(),
                        retry: String::new(),
                    }
                }
                Err(error) => {
                    let retry = new_id();
                    pending.failed.insert(retry.clone(), path);
                    Attached {
                        file: None,
                        name,
                        error,
                        retry,
                    }
                }
            }
        })
        .collect()
}

#[tauri::command]
pub async fn attach_pick(app: AppHandle) -> Res<Vec<Attached>> {
    // Debug builds only: e2e names the files, because the native picker needs OS keyboard input.
    let picked: Option<Vec<PathBuf>> = match std::env::var("LUMEN_E2E_PICK_FILES") {
        Ok(v) if cfg!(debug_assertions) => Some(v.split('|').map(PathBuf::from).collect()),
        _ => {
            let (tx, rx) = oneshot::channel();
            app.dialog()
                .file()
                .set_title("Attach files")
                .pick_files(move |p| {
                    let _ = tx.send(p);
                });
            rx.await
                .ok()
                .flatten()
                .map(|v| v.into_iter().filter_map(|p| p.into_path().ok()).collect())
        }
    };
    match picked {
        Some(paths) if !paths.is_empty() => Ok(import_paths(&app, paths).await),
        _ => Ok(vec![]),
    }
}

#[tauri::command]
pub async fn attach_retry(
    app: AppHandle,
    state: State<'_, AppState>,
    retry: String,
) -> Res<Attached> {
    let path = state.pending.lock().unwrap().failed.remove(&retry);
    let Some(path) = path else {
        return Err("That file can't be retried. Attach it again.".into());
    };
    Ok(import_paths(&app, vec![path]).await.remove(0))
}

/// The composer no longer holds the file. Its stored copy goes at the next clean-up.
#[tauri::command]
pub fn attach_discard(state: State<AppState>, id: String) {
    state.pending.lock().unwrap().files.remove(&id);
}

/// A small data: URL thumbnail for an image the composer holds or a chat refers to.
#[tauri::command]
pub fn attach_preview(state: State<AppState>, id: String) -> Option<String> {
    if !files::valid_id(&id) {
        return None;
    }
    let f = state.pending.lock().unwrap().files.get(&id).cloned();
    let st = state.store.lock().unwrap();
    let f = f.or_else(|| {
        st.convs
            .iter()
            .flat_map(|c| c.messages.iter().flat_map(|m| m.files.iter()))
            .find(|f| f.id == id)
            .cloned()
    })?;
    files::preview(&st.dir, &f)
}

/// The files for a message: each id must be one the composer holds or the chat already has.
pub fn take_files(state: &AppState, ids: &[String], known: &[FileRef]) -> Res<Vec<FileRef>> {
    let pending = state.pending.lock().unwrap();
    ids.iter()
        .map(|id| {
            pending
                .files
                .get(id)
                .or_else(|| known.iter().find(|f| &f.id == id))
                .cloned()
                .ok_or_else(|| {
                    "An attachment is no longer available. Remove it and attach the file again."
                        .to_string()
                })
        })
        .collect()
}

/* Folders */

async fn pick_folder(app: &AppHandle) -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        if let Ok(p) = std::env::var("LUMEN_E2E_PICK_DIR") {
            return Some(p.into());
        }
    }
    let (tx, rx) = oneshot::channel();
    app.dialog()
        .file()
        .set_title("Add a workspace folder")
        .pick_folder(move |p| {
            let _ = tx.send(p);
        });
    rx.await.ok().flatten().and_then(|p| p.into_path().ok())
}

async fn folder_from_picker(app: &AppHandle) -> Res<Option<WorkspaceFolder>> {
    let Some(p) = pick_folder(app).await else {
        return Ok(None);
    };
    let root = workspace::canonical_root(&p)?;
    Ok(Some(WorkspaceFolder {
        id: new_id(),
        path: workspace::display(&root),
    }))
}

/// Adds a folder to a chat. For a chat not sent yet the folder is held until the first message.
#[tauri::command]
pub async fn chat_add_folder(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    conv_id: String,
) -> Res<Option<WorkspaceFolder>> {
    let Some(f) = folder_from_picker(&app).await? else {
        return Ok(None);
    };
    let mut st = state.store.lock().unwrap();
    match st.convs.iter_mut().find(|c| c.id == conv_id) {
        Some(c) => {
            if c.workspaces.iter().any(|w| w.path == f.path) {
                return Err("That folder is already in this chat.".into());
            }
            c.workspaces.push(f.clone());
            st.save_convs()?;
            changed(&app, window.label(), "conversations");
        }
        None => {
            state
                .pending
                .lock()
                .unwrap()
                .dirs
                .insert(f.id.clone(), f.clone());
        }
    }
    Ok(Some(f))
}

#[tauri::command]
pub fn chat_remove_folder(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    conv_id: String,
    folder_id: String,
) -> Res<()> {
    state.pending.lock().unwrap().dirs.remove(&folder_id);
    let mut st = state.store.lock().unwrap();
    if let Some(c) = st.convs.iter_mut().find(|c| c.id == conv_id) {
        c.workspaces.retain(|w| w.id != folder_id);
        st.save_convs()?;
        changed(&app, window.label(), "conversations");
    }
    Ok(())
}

pub fn take_dirs(state: &AppState, ids: &[String]) -> Vec<WorkspaceFolder> {
    let mut pending = state.pending.lock().unwrap();
    ids.iter()
        .filter_map(|id| pending.dirs.remove(id))
        .collect()
}

/// Opens a folder Lumen knows (a project's, a chat's or one held for a new chat) in Explorer.
#[tauri::command]
pub fn folder_open(state: State<AppState>, path: String) -> Res<()> {
    let known = {
        let st = state.store.lock().unwrap();
        st.settings
            .projects
            .iter()
            .flat_map(|p| p.folders.iter())
            .any(|f| f.path == path)
            || st
                .convs
                .iter()
                .flat_map(|c| c.workspaces.iter())
                .any(|f| f.path == path)
            || state
                .pending
                .lock()
                .unwrap()
                .dirs
                .values()
                .any(|f| f.path == path)
    };
    if !known {
        return Err("Lumen only opens folders added to a project or chat.".into());
    }
    if !std::path::Path::new(&path).is_dir() {
        return Err("The folder is missing. It may have been moved, renamed or deleted.".into());
    }
    tauri_plugin_opener::open_path(path, None::<&str>).map_err(|e| e.to_string())
}

/* Projects */

/// Creates or edits a project's name, description, instructions and instruction-file setting.
/// Folders change only through the picker commands below.
#[tauri::command]
pub fn project_save(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    project: Project,
) -> Res<(SettingsView, String)> {
    let mut st = state.store.lock().unwrap();
    let name = clean_name(&project.name, 80);
    if name.is_empty() {
        return Err("Give the project a name.".into());
    }
    let id = if project.id.is_empty() {
        let p = Project {
            id: new_id(),
            folders: vec![],
            ..project
        };
        st.settings.projects.push(p);
        st.settings.projects.last().unwrap().id.clone()
    } else {
        let Some(p) = st.settings.projects.iter_mut().find(|p| p.id == project.id) else {
            return Err("That project no longer exists.".into());
        };
        p.name = project.name;
        p.description = project.description;
        p.instructions = project.instructions;
        p.instruction_files = project.instruction_files;
        p.id.clone()
    };
    st.settings.normalize();
    st.save_settings()?;
    changed(&app, window.label(), "settings");
    Ok((SettingsView::of(&st.settings), id))
}

/// Ok(false) when the person cancels. Chats in the project stay; they just leave it.
#[tauri::command]
pub async fn project_delete(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    id: String,
) -> Res<bool> {
    let (name, chats) = {
        let st = state.store.lock().unwrap();
        let Some(p) = st.settings.projects.iter().find(|p| p.id == id) else {
            return Err("That project no longer exists.".into());
        };
        (
            p.name.clone(),
            st.convs.iter().filter(|c| c.project == id).count(),
        )
    };
    let message = format!(
        "“{name}” will be deleted. {} Its folders and files on disk are not touched.",
        match chats {
            0 => "No chats use it.".to_string(),
            1 => "1 chat uses it; the chat stays but loses the project's instructions and folders."
                .to_string(),
            n => format!(
                "{n} chats use it; they stay but lose the project's instructions and folders."
            ),
        }
    );
    let Some(done) = confirm::ask(
        &app,
        &window,
        Ask {
            title: "Delete project",
            message: &message,
            ok: "Delete project",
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
        st.settings.projects.retain(|p| p.id != id);
        for c in st.convs.iter_mut().filter(|c| c.project == id) {
            c.project.clear();
        }
        // The project's Memory notes go with it, so they can never reach another chat.
        let before = st.memories.len();
        st.memories.retain(|m| m.project != id);
        if st.memories.len() != before {
            st.save_memories()?;
        }
        st.save_settings()?;
        st.save_convs()?;
        changed(&app, window.label(), "all");
        Ok(true)
    })();
    done.finish(r)
}

#[tauri::command]
pub async fn project_add_folder(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    id: String,
) -> Res<Option<SettingsView>> {
    let Some(f) = folder_from_picker(&app).await? else {
        return Ok(None);
    };
    let mut st = state.store.lock().unwrap();
    let Some(p) = st.settings.projects.iter_mut().find(|p| p.id == id) else {
        return Err("That project no longer exists.".into());
    };
    if p.folders.iter().any(|w| w.path == f.path) {
        return Err("That folder is already in this project.".into());
    }
    p.folders.push(f);
    st.save_settings()?;
    changed(&app, window.label(), "settings");
    Ok(Some(SettingsView::of(&st.settings)))
}

#[tauri::command]
pub fn project_remove_folder(
    app: AppHandle,
    window: WebviewWindow,
    state: State<AppState>,
    id: String,
    folder_id: String,
) -> Res<SettingsView> {
    let mut st = state.store.lock().unwrap();
    if let Some(p) = st.settings.projects.iter_mut().find(|p| p.id == id) {
        p.folders.retain(|f| f.id != folder_id);
    }
    st.save_settings()?;
    changed(&app, window.label(), "settings");
    Ok(SettingsView::of(&st.settings))
}

/* What a chat's next message will use */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderInfo {
    pub id: String,
    /// "project" or "chat".
    pub scope: &'static str,
    pub status: Status,
}

/// The folders a chat searches: the project's, then its own (or held ones for a new chat).
pub fn folders_for(
    settings: &Settings,
    project: &str,
    own: &[WorkspaceFolder],
) -> Vec<(&'static str, WorkspaceFolder)> {
    let mut out: Vec<(&'static str, WorkspaceFolder)> = settings
        .projects
        .iter()
        .filter(|p| p.id == project)
        .flat_map(|p| p.folders.iter().map(|f| ("project", f.clone())))
        .collect();
    for f in own {
        if !out.iter().any(|(_, o)| o.path == f.path) {
            out.push(("chat", f.clone()));
        }
    }
    out
}

/// For the context popover. `project` and `dirs` describe a chat not sent yet.
#[tauri::command]
pub async fn context_info(
    state: State<'_, AppState>,
    conv_id: String,
    project: String,
    dirs: Vec<String>,
    refresh: bool,
) -> Res<Value> {
    let (folders, project, off, sources, instruction_files, memory) = {
        let st = state.store.lock().unwrap();
        let conv = st.convs.iter().find(|c| c.id == conv_id);
        let project = conv.map(|c| c.project.clone()).unwrap_or(project);
        let own: Vec<WorkspaceFolder> = match conv {
            Some(c) => c.workspaces.clone(),
            None => {
                let p = state.pending.lock().unwrap();
                dirs.iter().filter_map(|d| p.dirs.get(d).cloned()).collect()
            }
        };
        let proj = st.settings.projects.iter().find(|p| p.id == project);
        let sources = conv
            .and_then(|c| c.messages.iter().rev().find(|m| !m.sources.is_empty()))
            .map(|m| m.sources.clone())
            .unwrap_or_default();
        (
            folders_for(&st.settings, &project, &own),
            proj.map(|p| json!({"id": p.id, "name": p.name, "hasInstructions": !p.instructions.trim().is_empty()})),
            conv.is_some_and(|c| c.workspace_off),
            sources,
            proj.is_none_or(|p| p.instruction_files),
            {
                let mem = &st.settings.experimental.memory;
                let count = |s| lumen_core::memory::in_scope(&st.memories, &project).filter(|m| m.scope == s).count();
                json!({"enabled": mem.enabled, "global": count(lumen_core::memory::Scope::Global),
                    "project": count(lumen_core::memory::Scope::Project), "budget": mem.budget_tokens})
            },
        )
    };
    let cache = state.cache.clone();
    let infos = tauri::async_runtime::spawn_blocking(move || {
        folders
            .into_iter()
            .map(|(scope, f)| FolderInfo {
                id: f.id.clone(),
                scope,
                status: workspace::status(&cache, &f.path, refresh),
            })
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(json!({
        "project": project,
        "folders": infos,
        "workspaceOff": off,
        "instructionFiles": instruction_files,
        "lastSources": sources,
        "memory": memory,
    }))
}

/// Gathers what the newest message gets from the chat's folders: instruction files and excerpts.
/// Runs off the async runtime; folders that are missing are skipped and named in a note.
pub async fn gather(
    cache: std::sync::Arc<workspace::Cache>,
    folders: Vec<WorkspaceFolder>,
    read_instructions: bool,
    message: String,
    budget: usize,
) -> (String, Vec<workspace::SourceRef>, Vec<String>) {
    tauri::async_runtime::spawn_blocking(move || {
        let mut notes = vec![];
        let mut roots = vec![];
        let mut instr = vec![];
        for f in &folders {
            let Ok(root) = workspace::canonical_root(std::path::Path::new(&f.path)) else {
                notes.push(format!(
                    "The folder {} is missing, so it wasn't searched.",
                    f.path
                ));
                continue;
            };
            let name = root
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| f.path.clone());
            if read_instructions {
                for (file, text) in workspace::instructions(&root) {
                    instr.push((format!("{name}/{file}"), text));
                }
            }
            let inv = cache.get(&root, false);
            roots.push((name, root, inv));
        }
        let mut block = lumen_core::engine::instruction_block(&instr);
        let r = workspace::retrieve(&roots, &message, budget.saturating_sub(block.len()));
        if !r.omitted.is_empty() {
            notes.push(format!(
                "{} more relevant files were left out to stay within the context budget.",
                r.omitted.len()
            ));
        }
        block += &r.text;
        (block, r.sources, notes)
    })
    .await
    .unwrap_or_default()
}

/// Lets the main window know about files dropped on it.
pub fn on_drop(app: &AppHandle, label: String, paths: Vec<PathBuf>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let results = import_paths(&app, paths).await;
        let _ = app.emit_to(label.as_str(), "files:dropped", json!(results));
    });
}

/// The state of a folder a project or chat already has (missing, file count, what was skipped).
#[tauri::command]
pub async fn folder_status(state: State<'_, AppState>, path: String, refresh: bool) -> Res<Status> {
    let known = {
        let st = state.store.lock().unwrap();
        st.settings
            .projects
            .iter()
            .flat_map(|p| p.folders.iter())
            .any(|f| f.path == path)
            || st
                .convs
                .iter()
                .flat_map(|c| c.workspaces.iter())
                .any(|f| f.path == path)
    };
    if !known {
        return Err("Lumen only reads folders added to a project or chat.".into());
    }
    let cache = state.cache.clone();
    tauri::async_runtime::spawn_blocking(move || workspace::status(&cache, &path, refresh))
        .await
        .map_err(|e| e.to_string())
}
