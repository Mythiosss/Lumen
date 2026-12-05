//! Starting points for common services. They only pre-fill a provider form; anything can be
//! edited, and any service with a supported protocol can be added from "Custom".

use crate::chat::Protocol;
use crate::config::{Auth, AuthKind, Caps, ModelCfg, Provider};

struct Def {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    protocol: Protocol,
    base: &'static str,
    auth: AuthKind,
}

const DEFS: [Def; 14] = [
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
        base: "https://api.together.xyz/v1",
        auth: AuthKind::Default,
    },
    Def {
        id: "fireworks",
        name: "Fireworks AI",
        description: "Fireworks' OpenAI-compatible inference API.",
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

fn anthropic_models() -> Vec<ModelCfg> {
    let m = |id: &str, alias: &str| ModelCfg {
        id: id.into(),
        alias: alias.into(),
        context: Some(1_000_000),
        caps: Caps {
            vision: true,
            image_input: true,
            tools: true,
            structured: true,
            reasoning: true,
            file_input: true,
            ..Caps::default()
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
    }
}
