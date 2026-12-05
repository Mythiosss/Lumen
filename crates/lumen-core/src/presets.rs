//! Starting points for common services. They only pre-fill a provider form; anything can be
//! edited, and any service with a supported protocol can be added from "Custom".

use crate::chat::Protocol;
use crate::config::{Auth, AuthKind, Fact, Facts, ModelCfg, Provider, Source, Tokens};

struct Def {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    protocol: Protocol,
    base: &'static str,
    auth: AuthKind,
}

const DEFS: [Def; 17] = [
    Def {
        id: "openai",
        name: "OpenAI",
        description: "Chat Completions at api.openai.com. Keys: platform.openai.com.",
        protocol: Protocol::Openai,
        base: "https://api.openai.com/v1",
        auth: AuthKind::Default,
    },
    Def {
        id: "openai-responses",
        name: "OpenAI (Responses API)",
        description: "The newer Responses endpoint at api.openai.com.",
        protocol: Protocol::Responses,
        base: "https://api.openai.com/v1",
        auth: AuthKind::Default,
    },
    Def {
        id: "anthropic",
        name: "Anthropic",
        description: "Claude models via the Messages API. Keys: console.anthropic.com.",
        protocol: Protocol::Anthropic,
        base: "https://api.anthropic.com",
        auth: AuthKind::Default,
    },
    Def {
        id: "gemini",
        name: "Google Gemini",
        description: "Gemini models via the Generative Language API. Keys: aistudio.google.com.",
        protocol: Protocol::Gemini,
        base: "https://generativelanguage.googleapis.com/v1beta",
        auth: AuthKind::Default,
    },
    Def {
        id: "mistral",
        name: "Mistral AI",
        description: "Mistral's chat API. Keys: console.mistral.ai.",
        protocol: Protocol::Openai,
        base: "https://api.mistral.ai/v1",
        auth: AuthKind::Default,
    },
    Def {
        id: "xai",
        name: "xAI",
        description: "Grok models via xAI's Responses API. Keys: console.x.ai.",
        protocol: Protocol::Responses,
        base: "https://api.x.ai/v1",
        auth: AuthKind::Default,
    },
    Def {
        id: "cerebras",
        name: "Cerebras",
        description: "Cerebras' OpenAI-compatible inference API. Keys: cloud.cerebras.ai.",
        protocol: Protocol::Openai,
        base: "https://api.cerebras.ai/v1",
        auth: AuthKind::Default,
    },
    Def {
        id: "openrouter",
        name: "OpenRouter",
        description: "Many vendors' models behind one OpenAI-compatible key.",
        protocol: Protocol::Openai,
        base: "https://openrouter.ai/api/v1",
        auth: AuthKind::Default,
    },
    Def {
        id: "deepseek",
        name: "DeepSeek",
        description: "DeepSeek's OpenAI-compatible API.",
        protocol: Protocol::Openai,
        base: "https://api.deepseek.com/v1",
        auth: AuthKind::Default,
    },
    Def {
        id: "groq",
        name: "Groq",
        description: "Groq's OpenAI-compatible API.",
        protocol: Protocol::Openai,
        base: "https://api.groq.com/openai/v1",
        auth: AuthKind::Default,
    },
    Def {
        id: "together",
        name: "Together AI",
        description: "Together's OpenAI-compatible API.",
        protocol: Protocol::Openai,
        base: "https://api.together.ai/v1",
        auth: AuthKind::Default,
    },
    Def {
        id: "fireworks",
        name: "Fireworks AI",
        description: "Fireworks' OpenAI-compatible inference API. Enter model ids by hand (accounts/fireworks/models/...).",
        protocol: Protocol::Openai,
        base: "https://api.fireworks.ai/inference/v1",
        auth: AuthKind::Default,
    },
    Def {
        id: "siliconflow",
        name: "SiliconFlow",
        description:
            "SiliconFlow's OpenAI-compatible API (use api.siliconflow.cn for the China region).",
        protocol: Protocol::Openai,
        base: "https://api.siliconflow.com/v1",
        auth: AuthKind::Default,
    },
    Def {
        id: "ollama",
        name: "Ollama",
        description: "A local Ollama server. No key needed.",
        protocol: Protocol::Openai,
        base: "http://localhost:11434/v1",
        auth: AuthKind::None,
    },
    Def {
        id: "lmstudio",
        name: "LM Studio",
        description: "LM Studio's local server. No key needed.",
        protocol: Protocol::Openai,
        base: "http://localhost:1234/v1",
        auth: AuthKind::None,
    },
    Def {
        id: "vllm",
        name: "vLLM",
        description: "A vLLM OpenAI-compatible server.",
        protocol: Protocol::Openai,
        base: "http://localhost:8000/v1",
        auth: AuthKind::None,
    },
    Def {
        id: "custom",
        name: "Custom endpoint",
        description: "Any service that speaks one of the supported protocols.",
        protocol: Protocol::Openai,
        base: "",
        auth: AuthKind::Default,
    },
];

/// The day bundled documentation facts were last checked against the providers' docs.
const DOCS_CHECKED: &str = "2026-12-05";

fn anthropic_models() -> Vec<ModelCfg> {
    // Anthropic's models overview (read 2026-12-05): 1M-token context, and "all current models
    // support ... image input ... and tool use". Structured output is not stated there for every
    // model, so it stays unknown until the account's model list reports it.
    let doc = |value| {
        Some(Fact {
            value,
            source: Source::Docs,
            checked: Some(DOCS_CHECKED.into()),
        })
    };
    let m = |id: &str, alias: &str| ModelCfg {
        id: id.into(),
        alias: alias.into(),
        facts: Facts {
            context: Some(Tokens {
                value: 1_000_000,
                source: Source::Docs,
                checked: Some(DOCS_CHECKED.into()),
            }),
            tools: doc(true),
            image_input: doc(true),
            ..Default::default()
        },
        ..Default::default()
    };
    vec![
        m("claude-opus-5-5", "Opus 5.5"),
        m("claude-sonnet-5-5", "Sonnet 5.5"),
        m("claude-haiku-5-5", "Haiku 5.5"),
        m("claude-fable-5-2", "Fable 5.2"),
    ]
}

pub fn preset(id: &str) -> Option<Provider> {
    let d = DEFS.iter().find(|d| d.id == id)?;
    let models = if d.id == "anthropic" {
        anthropic_models()
    } else {
        vec![]
    };
    Some(Provider {
        id: String::new(),
        service: service_id(d.id).into(),
        name: if d.id == "custom" {
            String::new()
        } else {
            d.name.into()
        },
        description: d.description.into(),
        protocol: d.protocol,
        base_url: d.base.into(),
        auth: Auth {
            kind: d.auth,
            ..Default::default()
        },
        default_model: models.first().map(|m| m.id.clone()).unwrap_or_default(),
        models,
        ..Default::default()
    })
}

/// The service a preset belongs to. Both OpenAI presets are one service with two protocols.
pub fn service_id(preset: &str) -> &str {
    match preset {
        "openai-responses" => "openai",
        p => p,
    }
}

/// The service of a provider saved before schema 2: the preset with the same base URL, else "custom".
pub fn service_for(p: &Provider) -> String {
    let norm = |u: &str| u.trim().trim_end_matches('/').to_ascii_lowercase();
    let base = norm(&p.base_url);
    if base == "https://api.together.xyz/v1" {
        return "together".into(); // the preset's address before Stage D
    }
    DEFS.iter()
        .find(|d| d.id != "custom" && !base.is_empty() && norm(d.base) == base)
        .map_or("custom", |d| service_id(d.id))
        .into()
}

/// (preset id, display name, description) for the "Add provider" menu.
pub fn list() -> Vec<(&'static str, &'static str, &'static str)> {
    DEFS.iter().map(|d| (d.id, d.name, d.description)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_validates_once_named() {
        for (id, _, _) in list() {
            let mut p = preset(id).unwrap();
            if p.name.is_empty() {
                p.name = "Mine".into();
                p.base_url = "https://example.com/v1".into();
            }
            p.validate().unwrap_or_else(|e| panic!("{id}: {e}"));
        }
        assert_eq!(
            preset("anthropic").unwrap().default_model,
            "claude-opus-5-5"
        );
        assert!(preset("nope").is_none());
        // Stage C presets: base URLs and protocols from the official docs (docs/integrations.md).
        for (id, base, protocol) in [
            ("mistral", "https://api.mistral.ai/v1", Protocol::Openai),
            ("xai", "https://api.x.ai/v1", Protocol::Responses),
            ("cerebras", "https://api.cerebras.ai/v1", Protocol::Openai),
        ] {
            let p = preset(id).unwrap();
            assert_eq!(
                (p.base_url.as_str(), p.protocol, p.service.as_str()),
                (base, protocol, id)
            );
            assert!(
                p.models.is_empty(),
                "{id}: models come from the account's own list"
            );
        }
        // Stage D: Together's documented address; accounts saved with the old one keep their service.
        assert_eq!(
            preset("together").unwrap().base_url,
            "https://api.together.ai/v1"
        );
        let old = Provider {
            base_url: "https://api.together.xyz/v1/".into(),
            ..Default::default()
        };
        assert_eq!(service_for(&old), "together");
        // Bundled Anthropic models carry only what the docs state, marked as docs.
        let f = &preset("anthropic").unwrap().models[0].facts;
        assert_eq!(
            f.context.as_ref().map(|t| (t.value, t.source)),
            Some((1_000_000, Source::Docs))
        );
        assert_eq!(
            f.tools.as_ref().map(|x| (x.value, x.source)),
            Some((true, Source::Docs))
        );
        assert!(f.structured.is_none() && f.streaming.is_none());
    }
}
