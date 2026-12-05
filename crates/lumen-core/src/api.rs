//! Typed shapes of what the app's commands return. The UI's TypeScript types are generated from
//! these (and the settings types) by `cargo test`, into `ui/src/lib/bindings/`.

use crate::adapters::{self, Supports};
use crate::chat::Protocol;
use crate::config::{Appearance, Provider, Settings};
use crate::presets;
use crate::secrets::CredentialState;
use crate::store::Conversation;
use serde::Serialize;
use std::collections::BTreeMap;
use ts_rs::TS;

pub type Credentials = BTreeMap<String, CredentialState>;

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsView {
    #[serde(flatten)]
    pub settings: Settings,
    /// The shortcut map with defaults filled in; "" means disabled.
    pub shortcuts_effective: BTreeMap<String, String>,
}

impl SettingsView {
    pub fn of(s: &Settings) -> Self {
        SettingsView {
            settings: s.clone(),
            shortcuts_effective: s.shortcuts_effective(),
        }
    }
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PresetInfo {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DefaultAuth {
    pub header: String,
    pub prefix: String,
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProtocolInfo {
    pub id: Protocol,
    pub label: String,
    pub supports: Supports,
    /// "" when the user must supply a base URL.
    pub default_base: String,
    pub default_auth: DefaultAuth,
}

pub fn presets() -> Vec<PresetInfo> {
    presets::list()
        .into_iter()
        .map(|(id, name, description)| PresetInfo {
            id: id.into(),
            name: name.into(),
            description: description.into(),
        })
        .collect()
}

pub fn protocols() -> Vec<ProtocolInfo> {
    [
        Protocol::Openai,
        Protocol::Responses,
        Protocol::Anthropic,
        Protocol::Gemini,
    ]
    .into_iter()
    .map(|p| {
        let a = adapters::get(p);
        let (header, prefix) = a.default_auth();
        ProtocolInfo {
            id: p,
            label: p.label().into(),
            supports: a.supports(),
            default_base: a.default_base().into(),
            default_auth: DefaultAuth {
                header: header.into(),
                prefix: prefix.into(),
            },
        }
    })
    .collect()
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Bootstrap {
    pub settings: SettingsView,
    /// The chat view is still plain JS; it gets typed when it moves to Svelte.
    #[ts(type = "unknown[]")]
    pub conversations: Vec<Conversation>,
    pub credentials: Credentials,
    pub presets: Vec<PresetInfo>,
    pub protocols: Vec<ProtocolInfo>,
    pub notices: Vec<String>,
    pub os: String,
}

/// Result of saving or duplicating a provider.
#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProviderSaved {
    pub provider: Provider,
    pub settings: SettingsView,
    pub credentials: Credentials,
}

/// Result of deleting a provider or removing saved keys.
#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProvidersChanged {
    pub settings: SettingsView,
    pub credentials: Credentials,
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub path: String,
    #[ts(type = "number")]
    pub size: u64,
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DataInfo {
    pub dir: String,
    pub settings_file: FileInfo,
    pub conversations_file: FileInfo,
    pub conversations: u32,
    pub messages: u32,
    pub schema_version: u32,
    pub notices: Vec<String>,
    /// Number of providers with saved credentials.
    pub credentials: u32,
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct About {
    pub name: String,
    pub version: String,
    pub profile: String,
    pub target: String,
    pub rustc: String,
    pub tauri: String,
    pub webview: String,
    pub os: String,
    pub arch: String,
    pub data_dir: String,
}

/// How a confirmation looks: `danger` for actions that delete, `warning` for ones that stop or replace.
#[derive(Serialize, TS, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Tone {
    Danger,
    Warning,
}

/// What Lumen's confirmation window shows. Built in Rust from the app's own data; the chat page never
/// supplies any of it.
#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConfirmRequest {
    /// One-time id: an answer must name it, so a stale or repeated answer is rejected.
    pub id: String,
    pub title: String,
    pub message: String,
    /// The destructive button's label, such as "Remove keys".
    pub ok: String,
    pub tone: Tone,
    /// A wider dialog for longer messages.
    pub wide: bool,
    pub appearance: Appearance,
}
