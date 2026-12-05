//! Provider credentials, kept in the OS credential store (Windows Credential Manager, macOS
//! Keychain, Secret Service on Linux), never in Lumen's settings files. Every read and write goes
//! through `CredentialStore`, so the rules here are tested against `MemoryStore`.

use crate::config::Provider;
use crate::net::destination;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

const SERVICE: &str = "app.lumen.desktop";

/// Where credential values are kept, one string per account name.
pub trait CredentialStore: Send + Sync {
    fn get(&self, account: &str) -> Result<Option<String>, String>;
    fn set(&self, account: &str, value: &str) -> Result<(), String>;
    /// Removing an account that does not exist is not an error.
    fn delete(&self, account: &str) -> Result<(), String>;
}

/// The operating system's credential store.
pub struct OsKeyring;

fn entry(account: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, account).map_err(|e| format!("Credential store unavailable: {e}"))
}

impl CredentialStore for OsKeyring {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        match entry(account)?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(format!("Could not read the credential store: {e}")),
        }
    }

    fn set(&self, account: &str, value: &str) -> Result<(), String> {
        entry(account)?
            .set_password(value)
            .map_err(|e| format!("Could not save to the credential store: {e}"))
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        match entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(format!("Could not remove the credential: {e}")),
        }
    }
}

/// An in-memory store for tests.
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);

impl CredentialStore for MemoryStore {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(account).cloned())
    }

    fn set(&self, account: &str, value: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(account.into(), value.into());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(account);
        Ok(())
    }
}

fn account(provider_id: &str) -> String {
    format!("provider:{provider_id}")
}

/// Shown when a provider's address changed after its key was saved.
pub const REENTER: &str = "The provider's address changed after its key was saved, so Lumen won't send that key to the new address. Enter the key again.";

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Secret {
    pub key: String,
    /// Custom header values by header name.
    pub headers: BTreeMap<String, String>,
    /// The provider address these values were saved for (`net::destination`). They are never sent anywhere else.
    pub origin: String,
}

/// What the settings form sends. Blank values keep what is already stored.
/// Input only: a key goes in through this and never comes back out.
#[derive(Deserialize, ts_rs::TS, Default, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SecretInput {
    #[ts(optional)]
    pub key: Option<String>,
    #[ts(as = "Option<bool>", optional)]
    pub clear_key: bool,
    /// Header name -> value. A blank value keeps the saved one.
    #[ts(as = "Option<BTreeMap<String, String>>", optional)]
    pub headers: BTreeMap<String, String>,
}

impl Secret {
    pub fn is_empty(&self) -> bool {
        self.key.is_empty() && self.headers.is_empty()
    }

    /// A provider's saved values; empty when there are none or they cannot be read.
    pub fn load(store: &dyn CredentialStore, id: &str) -> Secret {
        if id.is_empty() {
            return Secret::default();
        }
        store
            .get(&account(id))
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn store(&self, store: &dyn CredentialStore, id: &str) -> Result<(), String> {
        if self.is_empty() {
            return Secret::delete(store, id);
        }
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        store.set(&account(id), &json)
    }

    pub fn delete(store: &dyn CredentialStore, id: &str) -> Result<(), String> {
        store.delete(&account(id))
    }

    /// False when values exist but were saved for a different address than the provider's current one.
    pub fn usable_for(&self, p: &Provider) -> bool {
        self.is_empty() || self.origin == destination(p)
    }

    /// Applies form input; header values are kept only for headers the provider still lists.
    pub fn merge(mut self, input: &SecretInput, header_names: &[String]) -> Secret {
        if input.clear_key {
            self.key.clear();
        } else if let Some(k) = input
            .key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
        {
            self.key = k.to_string();
        }
        for (name, value) in &input.headers {
            if !value.is_empty() {
                self.headers.insert(name.trim().to_string(), value.clone());
            }
        }
        self.headers
            .retain(|name, _| header_names.iter().any(|h| h == name));
        self
    }

    /// Applies form input for a provider whose address is now `dest`. When the address changed, saved
    /// values are dropped rather than sent to the new address; None means one of them must be entered again.
    pub fn rebind(
        self,
        input: &SecretInput,
        header_names: &[String],
        dest: &str,
    ) -> Option<Secret> {
        let moved = self.origin != dest;
        let lost_key = !self.key.is_empty()
            && !input.clear_key
            && input.key.as_deref().is_none_or(|k| k.trim().is_empty());
        let lost_header = self
            .headers
            .keys()
            .any(|h| header_names.contains(h) && input.headers.get(h).is_none_or(|v| v.is_empty()));
        if moved && (lost_key || lost_header) {
            return None;
        }
        let mut next = if moved { Secret::default() } else { self }.merge(input, header_names);
        next.origin = dest.to_string();
        Some(next)
    }

    /// Every secret value, for scrubbing text before it is shown.
    pub fn values(&self) -> Vec<&str> {
        std::iter::once(self.key.as_str())
            .chain(self.headers.values().map(String::as_str))
            .filter(|s| s.len() >= 4)
            .collect()
    }
}

/// The saved values for sending a request, refused when the provider's address changed since they were saved.
pub fn for_request(store: &dyn CredentialStore, p: &Provider) -> Result<Secret, String> {
    let s = Secret::load(store, &p.id);
    if s.usable_for(p) {
        Ok(s)
    } else {
        Err(format!("{}: {REENTER}", p.name))
    }
}

/// The values that would be saved for `p` after applying form input (see `Secret::rebind`).
pub fn after_input(
    store: &dyn CredentialStore,
    p: &Provider,
    input: &SecretInput,
) -> Result<Secret, String> {
    Secret::load(store, &p.id)
        .rebind(input, &p.headers, &destination(p))
        .ok_or_else(|| REENTER.to_string())
}

/// Moves the single API key of the earliest Lumen layout to the provider created for it.
pub fn migrate_legacy_key(store: &dyn CredentialStore, p: &Provider) {
    const LEGACY: &str = "anthropic-api-key";
    if let Ok(Some(key)) = store.get(LEGACY) {
        let s = Secret {
            key,
            headers: BTreeMap::new(),
            origin: destination(p),
        };
        if s.store(store, &p.id).is_ok() {
            let _ = store.delete(LEGACY);
        }
    }
}

/// Replaces every secret in `text`, and the value of any `key=`-style credential a server echoed back.
pub fn redact(text: &str, secrets: &[&str]) -> String {
    let mut out = text.to_string();
    for s in secrets {
        out = out.replace(s, "••••");
    }
    const NAMES: [&str; 6] = [
        "access_token",
        "api_key",
        "api-key",
        "apikey",
        "token",
        "key",
    ];
    let bytes = out.as_bytes();
    let mut cleaned = String::with_capacity(out.len());
    let mut i = 0;
    'scan: while i < out.len() {
        let at_word_start = i == 0
            || !(bytes[i - 1].is_ascii_alphanumeric()
                || bytes[i - 1] == b'_'
                || bytes[i - 1] == b'-');
        if at_word_start {
            for name in NAMES {
                let end = i + name.len();
                if out.len() > end
                    && bytes[i..end].eq_ignore_ascii_case(name.as_bytes())
                    && bytes[end] == b'='
                {
                    let value_end = out[end + 1..]
                        .find(|c: char| {
                            c == '&' || c.is_whitespace() || c == '"' || c == '\'' || c == ','
                        })
                        .map_or(out.len(), |v| end + 1 + v);
                    cleaned.push_str(&out[i..=end]);
                    cleaned.push_str("••••");
                    i = value_end;
                    continue 'scan;
                }
            }
        }
        let ch = out[i..].chars().next().unwrap_or(' ');
        cleaned.push(ch);
        i += ch.len_utf8();
    }
    cleaned
}

/// What the UI may know about a provider's saved credentials: whether they exist, never their values.
#[derive(Serialize, ts_rs::TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CredentialState {
    pub has_key: bool,
    /// Names of custom headers that have a saved value.
    pub headers: Vec<String>,
    /// Values were saved for a different address, so they are not sent until entered again.
    pub needs_reentry: bool,
}

pub fn states(
    store: &dyn CredentialStore,
    providers: &[Provider],
) -> BTreeMap<String, CredentialState> {
    providers
        .iter()
        .map(|p| {
            let s = Secret::load(store, &p.id);
            let state = CredentialState {
                has_key: !s.key.is_empty(),
                headers: s.headers.keys().cloned().collect(),
                needs_reentry: !s.usable_for(p),
            };
            (p.id.clone(), state)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_keeps_blank_fields_and_drops_removed_headers() {
        let stored = Secret {
            key: "sk-old".into(),
            headers: BTreeMap::from([("X-A".into(), "a".into()), ("X-Gone".into(), "g".into())]),
            ..Default::default()
        };
        let input = SecretInput {
            key: Some("  ".into()),
            headers: BTreeMap::from([("X-A".into(), "".into()), ("X-B".into(), "b".into())]),
            ..Default::default()
        };
        let m = stored.clone().merge(&input, &["X-A".into(), "X-B".into()]);
        assert_eq!(m.key, "sk-old");
        assert_eq!(
            m.headers,
            BTreeMap::from([("X-A".into(), "a".into()), ("X-B".into(), "b".into())])
        );
        let cleared = stored.merge(
            &SecretInput {
                clear_key: true,
                key: Some("ignored".into()),
                ..Default::default()
            },
            &[],
        );
        assert!(cleared.key.is_empty() && cleared.headers.is_empty());
    }

    #[test]
    fn saved_values_are_never_carried_to_a_new_address() {
        let names = vec!["X-Org".to_string()];
        let saved = Secret {
            key: "sk-1".into(),
            headers: BTreeMap::from([("X-Org".into(), "o".into())]),
            origin: "https://a.example".into(),
        };
        let blank = SecretInput::default();
        // Same address: blank input keeps everything.
        assert_eq!(
            saved
                .clone()
                .rebind(&blank, &names, "https://a.example")
                .unwrap(),
            saved
        );
        // New address with nothing re-entered: refused.
        assert!(saved
            .clone()
            .rebind(&blank, &names, "https://evil.example")
            .is_none());
        // New address, only the key re-entered: the old header value would be lost, so still refused.
        let key_only = SecretInput {
            key: Some("sk-2".into()),
            ..Default::default()
        };
        assert!(saved
            .clone()
            .rebind(&key_only, &names, "https://b.example")
            .is_none());
        // Everything re-entered: accepted, and nothing old survives.
        let full = SecretInput {
            key: Some("sk-2".into()),
            headers: BTreeMap::from([("X-Org".into(), "o2".into())]),
            ..Default::default()
        };
        let moved = saved
            .clone()
            .rebind(&full, &names, "https://b.example")
            .unwrap();
        assert_eq!(
            (
                moved.key.as_str(),
                moved.headers["X-Org"].as_str(),
                moved.origin.as_str()
            ),
            ("sk-2", "o2", "https://b.example")
        );
        // Clearing the key on a move is allowed when no header value is lost.
        let clear = SecretInput {
            clear_key: true,
            ..Default::default()
        };
        assert!(Secret {
            headers: BTreeMap::new(),
            ..saved.clone()
        }
        .rebind(&clear, &names, "https://b.example")
        .unwrap()
        .is_empty());
        // Nothing saved yet: binds to the first address.
        assert_eq!(
            Secret::default()
                .rebind(&key_only, &names, "https://b.example")
                .unwrap()
                .origin,
            "https://b.example"
        );
    }

    #[test]
    fn redaction_removes_known_secrets_and_query_keys() {
        let s = redact(
            "bad key sk-live-123456 at https://x.example/v1?alt=sse&key=AIzaSECRET and api_key=zzz",
            &["sk-live-123456"],
        );
        assert!(!s.contains("sk-live-123456"));
        assert!(!s.contains("AIzaSECRET"));
        assert!(!s.contains("zzz"));
        assert!(s.contains("alt=sse"));
        assert_eq!(redact("no secrets here", &[]), "no secrets here");
    }

    fn round_trip(store: &dyn CredentialStore, id: &str) {
        let s = Secret {
            key: "sk-test-roundtrip".into(),
            headers: BTreeMap::from([("X-Org".into(), "org-1".into())]),
            origin: "https://x.example:443".into(),
        };
        s.store(store, id).unwrap();
        assert_eq!(Secret::load(store, id), s);
        Secret::delete(store, id).unwrap();
        assert_eq!(Secret::load(store, id), Secret::default());
        Secret::delete(store, id).unwrap();
        Secret::default().store(store, id).unwrap();
        assert_eq!(Secret::load(store, id), Secret::default());
    }

    #[test]
    fn credential_states_report_presence_never_values() {
        let store = MemoryStore::default();
        let p = Provider {
            id: "p1".into(),
            name: "P".into(),
            base_url: "https://api.example.com/v1".into(),
            headers: vec!["X-Org".into()],
            ..Default::default()
        };
        let input = SecretInput {
            key: Some("sk-very-secret".into()),
            headers: BTreeMap::from([("X-Org".into(), "org-hidden".into())]),
            ..Default::default()
        };
        after_input(&store, &p, &input)
            .unwrap()
            .store(&store, &p.id)
            .unwrap();
        let st = states(&store, std::slice::from_ref(&p));
        assert_eq!(
            st["p1"],
            CredentialState {
                has_key: true,
                headers: vec!["X-Org".into()],
                needs_reentry: false
            }
        );
        let json = serde_json::to_string(&st).unwrap();
        assert!(!json.contains("sk-very-secret") && !json.contains("org-hidden"));
        let moved = Provider {
            base_url: "https://other.example.com/v1".into(),
            ..p
        };
        assert!(states(&store, &[moved])["p1"].needs_reentry);
    }

    #[test]
    fn memory_store_round_trip_and_delete() {
        round_trip(&MemoryStore::default(), "p1");
    }

    // Uses the real OS credential store with a throwaway id, and removes it again.
    #[test]
    fn os_keyring_round_trip_and_delete() {
        round_trip(&OsKeyring, &format!("test-{}", std::process::id()));
    }

    #[test]
    fn requests_and_saves_respect_the_bound_address() {
        let store = MemoryStore::default();
        let mut p = Provider {
            id: "p1".into(),
            name: "Gateway".into(),
            base_url: "https://a.example/v1".into(),
            ..Default::default()
        };
        let key = SecretInput {
            key: Some("sk-1".into()),
            ..Default::default()
        };
        after_input(&store, &p, &key)
            .unwrap()
            .store(&store, &p.id)
            .unwrap();
        assert_eq!(for_request(&store, &p).unwrap().key, "sk-1");
        // Same server, different path: still usable.
        p.base_url = "https://a.example/v2".into();
        assert!(for_request(&store, &p).is_ok());
        // Different server: refused for requests and for saving without the key.
        p.base_url = "https://evil.example/v1".into();
        assert!(for_request(&store, &p)
            .unwrap_err()
            .contains("Enter the key again"));
        assert_eq!(
            after_input(&store, &p, &SecretInput::default()).unwrap_err(),
            REENTER
        );
        // Re-entered: saved for the new address.
        after_input(
            &store,
            &p,
            &SecretInput {
                key: Some("sk-2".into()),
                ..Default::default()
            },
        )
        .unwrap()
        .store(&store, &p.id)
        .unwrap();
        assert_eq!(for_request(&store, &p).unwrap().key, "sk-2");
    }

    #[test]
    fn legacy_key_moves_to_its_provider_and_is_bound() {
        let store = MemoryStore::default();
        store.set("anthropic-api-key", "sk-ant-old").unwrap();
        let p = Provider {
            id: "anthropic".into(),
            protocol: crate::chat::Protocol::Anthropic,
            ..Default::default()
        };
        migrate_legacy_key(&store, &p);
        assert_eq!(store.get("anthropic-api-key").unwrap(), None);
        let s = for_request(&store, &p).unwrap();
        assert_eq!(
            (s.key.as_str(), s.origin.as_str()),
            ("sk-ant-old", "https://api.anthropic.com")
        );
    }
}
