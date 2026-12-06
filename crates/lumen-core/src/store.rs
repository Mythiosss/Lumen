//! Local persistence: `settings.json` and `conversations.json` in the app data folder. Writes are
//! atomic, unreadable files are set aside instead of overwritten, and older layouts are migrated.
//! Secrets are never written here; they live in the OS credential store.

use crate::chat::{Message, Part, Role};
use crate::config::{ModelRef, Params, Settings, SCHEMA_VERSION};
use crate::net::now_ms;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum InstrMode {
    /// Use the instruction preset chosen in Settings.
    #[default]
    Inherit,
    Preset,
    Custom,
    None,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ConvInstructions {
    pub mode: InstrMode,
    pub preset: String,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub messages: Vec<Message>,
    pub created: u64,
    pub updated: u64,
    pub provider: String,
    pub model: String,
    pub params: Params,
    pub instructions: ConvInstructions,
    /// Project id, or empty. The project supplies instructions and default folders.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub project: String,
    /// Sidebar chat folder id, or empty for Unfiled.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub folder: String,
    /// Folders added to this chat only. They never change the project's folders.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub workspaces: Vec<crate::config::WorkspaceFolder>,
    /// Workspace folders are not searched for this chat.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub workspace_off: bool,
}

impl Conversation {
    /// Every attachment id the chat still points to.
    pub fn file_ids(&self) -> impl Iterator<Item = &str> {
        self.messages
            .iter()
            .flat_map(|m| m.files.iter().map(|f| f.id.as_str()))
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct ConvFile {
    version: u32,
    conversations: Vec<Conversation>,
}

pub struct Store {
    pub dir: PathBuf,
    pub settings: Settings,
    pub convs: Vec<Conversation>,
    /// Experimental Memory notes (memory.json). Kept even while Memory is off.
    pub memories: Vec<crate::memory::Memory>,
    /// Things the user should know about how data was loaded (recovery, migration).
    pub notices: Vec<String>,
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    // Chats are private: owner-only on Unix. Windows profile folders are already per-user.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("Could not protect {}: {e}", path.display()))?;
    }
    fs::rename(&tmp, path).map_err(|e| format!("Could not replace {}: {e}", path.display()))
}

fn read_or_recover<T: DeserializeOwned + Default>(path: &Path, notices: &mut Vec<String>) -> T {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    match fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => T::default(),
        Err(e) => {
            notices.push(format!("{name} could not be opened ({e}). Lumen is using defaults and will not overwrite it until you change something."));
            T::default()
        }
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            let kept = path.with_extension(format!("corrupt-{}.json", now_ms()));
            let _ = fs::rename(path, &kept);
            notices.push(format!(
                "{name} was damaged ({e}), so Lumen started with defaults. The original was kept as {}.",
                kept.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
            ));
            T::default()
        }),
    }
}

impl Store {
    pub fn settings_path(&self) -> PathBuf {
        self.dir.join("settings.json")
    }
    pub fn convs_path(&self) -> PathBuf {
        self.dir.join("conversations.json")
    }

    pub fn load(dir: &Path, creds: &dyn crate::secrets::CredentialStore) -> Store {
        let mut notices = vec![];
        let mut store = Store {
            dir: dir.to_path_buf(),
            settings: Settings::default(),
            convs: vec![],
            memories: vec![],
            notices: vec![],
        };
        let legacy = dir.join("data.json");
        if !store.settings_path().exists() && legacy.exists() {
            match fs::read(&legacy)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            {
                Some(v) => {
                    let (settings, convs) = migrate_legacy(&v);
                    store.settings = settings;
                    store.convs = convs;
                    if let Some(p) = store
                        .settings
                        .providers
                        .iter()
                        .find(|p| p.id == "anthropic")
                    {
                        crate::secrets::migrate_legacy_key(creds, p);
                    }
                    let _ = fs::rename(&legacy, dir.join("data.migrated-v0.json"));
                    notices.push(
                        "Imported settings and chats from an earlier version of Lumen.".into(),
                    );
                    let _ = store.save_settings();
                    let _ = store.save_convs();
                }
                None => notices
                    .push("An older data.json could not be read and was left untouched.".into()),
            }
        } else {
            let raw: Value = read_or_recover(&store.settings_path(), &mut notices);
            let version = raw["version"].as_u64().unwrap_or(0) as u32;
            if version > SCHEMA_VERSION {
                let _ = fs::copy(
                    store.settings_path(),
                    dir.join(format!("settings.backup-v{version}.json")),
                );
                notices.push(format!("Settings were saved by a newer Lumen (schema {version}). Options this version doesn't know are ignored; a copy was kept."));
            }
            store.settings = if raw.is_null() {
                Settings::default()
            } else {
                serde_json::from_value(raw).unwrap_or_else(|e| {
                    notices.push(format!(
                        "Some settings had unexpected values ({e}); defaults are used instead."
                    ));
                    Settings::default()
                })
            };
            if (1..SCHEMA_VERSION).contains(&version) {
                // Kept so this Lumen's upgrade can be undone by going back to the older version.
                let _ = fs::copy(
                    store.settings_path(),
                    dir.join(format!("settings.backup-v{version}.json")),
                );
                if recover_accounts(dir, &mut store.settings.providers) {
                    notices.push("An older Lumen saved these settings without account names. They were restored from the copy kept at the time.".into());
                }
            }
            let file: ConvFile = read_or_recover(&store.convs_path(), &mut notices);
            store.convs = file.conversations;
        }
        let mem: crate::memory::MemoryFile = read_or_recover(&store.memory_path(), &mut notices);
        store.memories = mem.memories;
        store.settings.normalize();
        store.notices = notices;
        store
    }

    pub fn save_settings(&self) -> Result<(), String> {
        write_atomic(
            &self.settings_path(),
            &serde_json::to_vec_pretty(&self.settings).map_err(|e| e.to_string())?,
        )
    }

    pub fn memory_path(&self) -> PathBuf {
        self.dir.join("memory.json")
    }

    pub fn save_memories(&self) -> Result<(), String> {
        let file = json!({"version": 1, "memories": self.memories});
        write_atomic(
            &self.memory_path(),
            &serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?,
        )
    }

    pub fn save_convs(&self) -> Result<(), String> {
        let file = json!({"version": SCHEMA_VERSION, "conversations": self.convs});
        write_atomic(
            &self.convs_path(),
            &serde_json::to_vec(&file).map_err(|e| e.to_string())?,
        )
    }

    /// How many chats a retention period of `days` would delete now (0 = keep forever).
    pub fn expired(&self, days: u32, now: u64) -> usize {
        self.convs
            .iter()
            .filter(|c| days > 0 && c.updated < now.saturating_sub(days as u64 * 86_400_000))
            .count()
    }

    /// Deletes chats older than the retention period. Returns how many were removed.
    pub fn apply_retention(&mut self, now: u64) -> usize {
        let days = self.settings.privacy.retention_days as u64;
        if days == 0 {
            return 0;
        }
        let cutoff = now.saturating_sub(days * 86_400_000);
        let before = self.convs.len();
        self.convs.retain(|c| c.updated >= cutoff);
        before - self.convs.len()
    }
}

/// Converts the single-file layout (data.json with one Anthropic key) to the current schema.
pub fn migrate_legacy(v: &Value) -> (Settings, Vec<Conversation>) {
    let mut s = Settings::default();
    let old = &v["settings"];
    s.prompts.system = old["system"].as_str().unwrap_or("").to_string();
    let mut p = crate::presets::preset("anthropic").expect("anthropic preset");
    p.id = "anthropic".into();
    p.base_url = old["baseURL"]
        .as_str()
        .unwrap_or("")
        .trim()
        .trim_end_matches('/')
        .to_string();
    if let Some(m) = old["model"].as_str().filter(|m| !m.is_empty()) {
        if p.model(m).is_none() {
            p.models.push(crate::config::ModelCfg {
                id: m.into(),
                ..Default::default()
            });
        }
        p.default_model = m.into();
    }
    s.default_model = ModelRef {
        provider: p.id.clone(),
        model: p.default_model.clone(),
    };
    s.providers.push(p);
    let convs = v["conversations"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let messages = c["messages"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|m| {
                    let parts = match &m["content"] {
                        Value::String(t) => vec![Part::Text { text: t.clone() }],
                        Value::Array(blocks) => blocks
                            .iter()
                            .cloned()
                            .map(crate::adapters::anthropic_part)
                            .collect(),
                        _ => vec![],
                    };
                    let role = if m["role"] == "assistant" {
                        Role::Assistant
                    } else {
                        Role::User
                    };
                    let model = m["model"].as_str().map(String::from);
                    Message {
                        role,
                        parts,
                        provider: model.as_ref().map(|_| "anthropic".to_string()),
                        model,
                        usage: None,
                        ..Default::default()
                    }
                })
                .collect();
            let updated = c["updated"].as_u64().unwrap_or(0);
            Conversation {
                id: c["id"].as_str().unwrap_or_default().to_string(),
                title: c["title"].as_str().unwrap_or("Untitled").to_string(),
                messages,
                created: updated,
                updated,
                provider: "anthropic".into(),
                model: s.default_model.model.clone(),
                ..Default::default()
            }
        })
        .filter(|c| !c.id.is_empty())
        .collect();
    (s, convs)
}

pub fn export_json(convs: &[Conversation]) -> Value {
    json!({"lumen": "conversations", "version": SCHEMA_VERSION, "exported": now_ms(), "conversations": convs})
}

pub fn export_markdown(convs: &[Conversation]) -> String {
    let mut out = String::new();
    for c in convs {
        out.push_str(&format!("# {}\n\n", c.title));
        for m in &c.messages {
            let who = match (m.role, &m.model) {
                (Role::User, _) => "You".to_string(),
                (Role::Assistant, Some(model)) => format!("Assistant ({model})"),
                (Role::Assistant, None) => "Assistant".to_string(),
            };
            out.push_str(&format!("**{who}:**\n\n{}\n\n", m.text().trim()));
        }
        out.push_str("---\n\n");
    }
    out
}

/// Reads a Lumen export, a backup, or a raw conversations file. Ids already present get new ones.
pub fn import(v: &Value, existing: &[Conversation]) -> Result<Vec<Conversation>, String> {
    let list = v.get("conversations").unwrap_or(v);
    let mut convs: Vec<Conversation> = serde_json::from_value(list.clone())
        .map_err(|e| format!("This file is not a Lumen conversation export ({e})."))?;
    for (i, c) in convs.iter_mut().enumerate() {
        if c.id.is_empty() || existing.iter().any(|e| e.id == c.id) {
            c.id = format!("imp-{}-{i}", now_ms());
        }
        if c.title.trim().is_empty() {
            c.title = "Imported chat".into();
        }
        // A file from elsewhere must not choose local folders for Lumen to read, or this
        // computer's projects and sidebar folders.
        c.workspaces.clear();
        c.workspace_off = false;
        c.project.clear();
        c.folder.clear();
    }
    Ok(convs)
}

/// An older Lumen (schema 1) drops `service` and `label` when it saves, but it first copies the newer file to
/// settings.backup-v{n}.json. Takes them back from the newest such copy, by account id, where they are empty.
fn recover_accounts(dir: &Path, providers: &mut [crate::config::Provider]) -> bool {
    let Some(copy) = (2..=SCHEMA_VERSION.max(2) + 8)
        .rev()
        .find_map(|n| fs::read(dir.join(format!("settings.backup-v{n}.json"))).ok())
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    else {
        return false;
    };
    let mut any = false;
    for p in providers.iter_mut().filter(|p| p.label.is_empty()) {
        let Some(old) = copy["providers"]
            .as_array()
            .and_then(|ps| ps.iter().find(|o| o["id"] == p.id.as_str()))
        else {
            continue;
        };
        if let (Some(service), Some(label)) = (old["service"].as_str(), old["label"].as_str()) {
            p.service = service.into();
            p.label = label.chars().take(60).collect();
            any = true;
        }
    }
    any
}

pub fn backup(settings: &Settings, convs: &[Conversation]) -> Value {
    json!({"lumen": "backup", "version": SCHEMA_VERSION, "created": now_ms(), "settings": settings, "conversations": convs})
}

pub fn restore(v: &Value) -> Result<(Settings, Vec<Conversation>), String> {
    if v["lumen"] != "backup" {
        return Err("This file is not a Lumen backup.".into());
    }
    let mut s: Settings = serde_json::from_value(v["settings"].clone())
        .map_err(|e| format!("The backup's settings could not be read ({e})."))?;
    // Accounts are checked as if saved in the editor, and ids must be unique: an id names a key entry.
    let mut ids = std::collections::HashSet::new();
    for p in &mut s.providers {
        if p.id.is_empty() || !ids.insert(p.id.clone()) {
            return Err(
                "The backup has two accounts with the same id, so it was not restored.".into(),
            );
        }
        p.validate()
            .map_err(|e| format!("The backup's “{}” account can't be used: {e}", p.name))?;
    }
    s.normalize();
    let convs = serde_json::from_value(v["conversations"].clone())
        .map_err(|e| format!("The backup's chats could not be read ({e})."))?;
    Ok((s, convs))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "lumen-test-{tag}-{}-{}",
            std::process::id(),
            now_ms()
        ));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = tempdir("rt");
        let mut s = Store::load(&dir, &crate::secrets::MemoryStore::default());
        assert!(s.notices.is_empty());
        s.settings.appearance.font_size = 17;
        s.convs.push(Conversation {
            id: "c1".into(),
            title: "Hi".into(),
            messages: vec![Message::user("x")],
            ..Default::default()
        });
        s.save_settings().unwrap();
        s.save_convs().unwrap();
        let again = Store::load(&dir, &crate::secrets::MemoryStore::default());
        assert_eq!(again.settings.appearance.font_size, 17);
        assert_eq!(again.convs, s.convs);
        assert!(!dir.join("settings.tmp").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn corrupted_files_are_kept_and_defaults_used() {
        let dir = tempdir("bad");
        fs::write(dir.join("settings.json"), "{ not json").unwrap();
        fs::write(dir.join("conversations.json"), "[1,2").unwrap();
        let s = Store::load(&dir, &crate::secrets::MemoryStore::default());
        assert_eq!(s.settings, {
            let mut d = Settings::default();
            d.normalize();
            d
        });
        assert!(s.convs.is_empty());
        assert_eq!(s.notices.len(), 2);
        let kept: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.contains("corrupt"))
            .collect();
        assert_eq!(kept.len(), 2);
        assert!(!dir.join("settings.json").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn newer_schema_is_loaded_with_a_backup() {
        let dir = tempdir("newer");
        fs::write(
            dir.join("settings.json"),
            r#"{"version": 99, "appearance": {"fontSize": 18}, "futureThing": true}"#,
        )
        .unwrap();
        let s = Store::load(&dir, &crate::secrets::MemoryStore::default());
        assert_eq!(s.settings.appearance.font_size, 18);
        assert!(dir.join("settings.backup-v99.json").exists());
        assert_eq!(s.notices.len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn imported_chats_bring_no_folders_or_project() {
        let v = json!({"conversations": [{"id": "x", "title": "T", "project": "p1", "folder": "f1",
            "workspaces": [{"id": "w", "path": "C:/Users/someone/.ssh"}], "workspaceOff": true}]});
        let c = &import(&v, &[]).unwrap()[0];
        assert!(
            c.workspaces.is_empty()
                && c.project.is_empty()
                && c.folder.is_empty()
                && !c.workspace_off
        );
    }

    #[test]
    fn schema_2_upgrades_to_3_without_touching_providers_or_chats() {
        let dir = tempdir("v2");
        let settings = r#"{"version": 2, "providers": [{"id": "p1", "service": "openai", "name": "OpenAI", "label": "Work", "protocol": "openai", "defaultModel": "gpt-5", "models": [{"id": "gpt-5"}]}], "lastConversation": "c1"}"#;
        let convs = r#"{"version": 2, "conversations": [{"id": "c1", "title": "Old", "created": 1, "updated": 2, "messages": [{"role": "user", "parts": [{"type": "text", "text": "hi"}]}]}]}"#;
        fs::write(dir.join("settings.json"), settings).unwrap();
        fs::write(dir.join("conversations.json"), convs).unwrap();
        let s = Store::load(&dir, &crate::secrets::MemoryStore::default());
        assert!(s.notices.is_empty(), "{:?}", s.notices);
        assert_eq!(s.settings.providers[0].label, "Work");
        assert!(s.settings.projects.is_empty() && s.settings.chat_folders.is_empty());
        assert_eq!(s.settings.chat_sort, crate::config::ChatSort::Updated);
        let c = &s.convs[0];
        assert!(
            c.project.is_empty()
                && c.folder.is_empty()
                && c.workspaces.is_empty()
                && !c.workspace_off
        );
        assert!(c.messages[0].files.is_empty());
        assert!(
            dir.join("settings.backup-v2.json").exists(),
            "the v2 file is kept for a downgrade"
        );
        s.save_settings().unwrap();
        s.save_convs().unwrap();
        let saved: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
        assert_eq!(saved["version"], SCHEMA_VERSION);
        // Empty new fields are left out of the chat file, so an older Lumen reads it unchanged.
        let chats = fs::read_to_string(dir.join("conversations.json")).unwrap();
        assert!(
            !chats.contains("workspaces")
                && !chats.contains("\"files\"")
                && !chats.contains("\"folder\"")
        );
        // Loading again changes nothing.
        let again = Store::load(&dir, &crate::secrets::MemoryStore::default());
        assert_eq!(again.settings, s.settings);
        assert_eq!(again.convs, s.convs);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_layout_is_migrated() {
        let dir = tempdir("legacy");
        let old = json!({
            "settings": {"model": "claude-sonnet-5-5", "baseURL": "https://gw.example/", "system": "Be kind."},
            "conversations": [{"id": "a", "title": "Old", "updated": 5, "messages": [
                {"role": "user", "content": "Hi"},
                {"role": "assistant", "model": "claude-sonnet-5-5", "content": [{"type": "thinking", "thinking": "", "signature": "s"}, {"type": "text", "text": "Hello"}]}
            ]}]
        });
        fs::write(dir.join("data.json"), old.to_string()).unwrap();
        let s = Store::load(&dir, &crate::secrets::MemoryStore::default());
        assert_eq!(s.settings.prompts.system, "Be kind.");
        assert_eq!(s.settings.providers[0].base_url, "https://gw.example");
        assert_eq!(
            s.settings.default_model,
            ModelRef {
                provider: "anthropic".into(),
                model: "claude-sonnet-5-5".into()
            }
        );
        assert_eq!(s.convs[0].messages[1].text(), "Hello");
        assert!(matches!(
            s.convs[0].messages[1].parts[0],
            Part::Native { .. }
        ));
        assert!(dir.join("data.migrated-v0.json").exists() && dir.join("settings.json").exists());
        let again = Store::load(&dir, &crate::secrets::MemoryStore::default());
        assert!(again.notices.is_empty() && again.convs.len() == 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn retention_export_import_backup() {
        let dir = tempdir("ret");
        let mut s = Store::load(&dir, &crate::secrets::MemoryStore::default());
        let day = 86_400_000;
        s.convs = vec![
            Conversation {
                id: "new".into(),
                title: "N".into(),
                updated: 10 * day,
                ..Default::default()
            },
            Conversation {
                id: "old".into(),
                title: "O".into(),
                updated: day,
                ..Default::default()
            },
        ];
        assert_eq!(s.apply_retention(10 * day), 0);
        assert_eq!((s.expired(0, 10 * day), s.expired(5, 10 * day)), (0, 1));
        s.settings.privacy.retention_days = 5;
        assert_eq!(s.apply_retention(10 * day), 1);
        assert_eq!(s.convs[0].id, "new");
        let exported = export_json(&s.convs);
        let imported = import(&exported, &s.convs).unwrap();
        assert_ne!(imported[0].id, "new");
        assert!(import(&json!({"conversations": "nope"}), &[]).is_err());
        assert!(export_markdown(&[Conversation {
            title: "T".into(),
            messages: vec![Message::user("q")],
            ..Default::default()
        }])
        .contains("**You:**\n\nq"));
        let b = backup(&s.settings, &s.convs);
        let (rs, rc) = restore(&b).unwrap();
        assert_eq!(rs.privacy.retention_days, 5);
        assert_eq!(rc.len(), 1);
        assert!(restore(&exported).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn restore_rejects_shared_ids_and_unusable_accounts() {
        let acct = |id: &str, endpoint: &str| json!({"id": id, "name": "OpenAI", "protocol": "openai", "baseUrl": "https://api.openai.com/v1", "endpoint": endpoint});
        let file = |ps: Vec<Value>| json!({"lumen": "backup", "settings": {"providers": ps}, "conversations": []});
        assert!(restore(&file(vec![acct("a", ""), acct("b", "")])).is_ok());
        assert!(restore(&file(vec![acct("a", ""), acct("a", "")]))
            .unwrap_err()
            .contains("same id"));
        assert!(restore(&file(vec![acct("", "")])).is_err());
        assert!(restore(&file(vec![acct("a", "https://x.co{model}/c")])).is_err());
    }

    #[test]
    fn account_names_come_back_after_an_older_lumen_saved_the_file() {
        let dir = std::env::temp_dir().join(format!("lumen-downgrade-{}", now_ms()));
        fs::create_dir_all(&dir).unwrap();
        let acct = |id: &str| json!({"id": id, "name": "OpenAI", "protocol": "openai", "baseUrl": "https://api.openai.com/v1"});
        let mut v2 = json!({"version": 2, "providers": [acct("a"), acct("b"), acct("c")]});
        v2["providers"][0]["service"] = "openai".into();
        v2["providers"][0]["label"] = "Personal".into();
        v2["providers"][1]["service"] = "openai".into();
        v2["providers"][1]["label"] = "Work".into();
        fs::write(dir.join("settings.backup-v2.json"), v2.to_string()).unwrap();
        // What schema 1 Lumen writes: same ids, no service or label; "c" was added in the old version.
        let v1 = json!({"version": 1, "providers": [acct("a"), acct("b"), acct("c")]});
        fs::write(dir.join("settings.json"), v1.to_string()).unwrap();
        let creds = crate::secrets::MemoryStore::default();
        let s = Store::load(&dir, &creds);
        let got: Vec<_> = s
            .settings
            .providers
            .iter()
            .map(|p| (p.id.as_str(), p.label.as_str()))
            .collect();
        assert_eq!(got, [("a", "Personal"), ("b", "Work"), ("c", "Account 3")]);
        assert!(s.notices.iter().any(|n| n.contains("restored")));
        assert!(
            dir.join("settings.backup-v1.json").exists(),
            "the schema 1 file is kept before upgrading"
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
