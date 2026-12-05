//! The conversation engine: turns settings, a provider, a model and a conversation into the
//! neutral request an adapter sends. It knows nothing about any provider's wire format.

use crate::chat::{Message, Role};
use crate::config::{resolve, Params, Provider, Resolved, Settings};
use crate::store::{Conversation, InstrMode};

pub struct Prepared {
    pub system: String,
    pub messages: Vec<Message>,
    pub resolved: Resolved,
    /// Earlier messages left out by the history limit or to fit the context window.
    pub dropped: usize,
}

/// The instruction preset in effect for a conversation: (name, text). Empty when none.
pub fn active_instruction(settings: &Settings, conv: &Conversation) -> (String, String) {
    let preset = |id: &str| {
        settings
            .prompts
            .presets
            .iter()
            .find(|p| p.id == id)
            .map(|p| (p.name.clone(), p.text.clone()))
            .unwrap_or_default()
    };
    match conv.instructions.mode {
        InstrMode::Inherit => preset(&settings.prompts.active),
        InstrMode::Preset => preset(&conv.instructions.preset),
        InstrMode::Custom => ("Custom instructions".into(), conv.instructions.text.clone()),
        InstrMode::None => Default::default(),
    }
}

/// Global system prompt, then the conversation's instruction, then the response style.
pub fn system_prompt(settings: &Settings, conv: &Conversation) -> String {
    let (_, instruction) = active_instruction(settings, conv);
    [
        settings.prompts.system.trim(),
        instruction.trim(),
        settings.behavior.style.instruction(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n")
}

/// `history` ends with the new user message. `request` is the most specific override layer.
pub fn prepare(
    settings: &Settings,
    p: &Provider,
    model: &str,
    conv: &Conversation,
    history: Vec<Message>,
    request: &Params,
) -> Prepared {
    let none = Params::default();
    let cfg = p.model(model);
    let resolved = resolve(&[
        &settings.behavior.params,
        &p.params,
        cfg.map(|m| &m.params).unwrap_or(&none),
        &conv.params,
        request,
    ]);
    let system = system_prompt(settings, conv);
    let mut msgs = history;
    let mut dropped = 0;

    let limit = settings.behavior.history_limit as usize;
    if limit > 0 && msgs.len() > limit + 1 {
        let cut = msgs.len() - (limit + 1);
        msgs.drain(..cut);
        dropped += cut;
    }

    if let (true, Some(window)) = (settings.behavior.fit_context, cfg.and_then(|m| m.context())) {
        // shortcut: ~3 characters per token is a deliberately cautious estimate; exact counts would need each provider's tokenizer.
        let est = |m: &Message| {
            serde_json::to_string(&m.parts)
                .map(|s| s.len() as u64 / 3)
                .unwrap_or(0)
                + 4
        };
        let budget = window.saturating_sub(resolved.sampling.max_tokens.unwrap_or(window / 8));
        let mut total = system.len() as u64 / 3 + msgs.iter().map(est).sum::<u64>();
        while total > budget && msgs.len() > 1 {
            total -= est(&msgs[0]);
            msgs.remove(0);
            dropped += 1;
        }
    }

    // A request must start with the user's turn.
    while msgs.len() > 1 && msgs[0].role != Role::User {
        msgs.remove(0);
        dropped += 1;
    }
    Prepared {
        system,
        messages: msgs,
        resolved,
        dropped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::Part;
    use crate::config::{ModelCfg, Preset, Style};
    use crate::store::ConvInstructions;

    fn reply(t: &str) -> Message {
        Message {
            role: Role::Assistant,
            parts: vec![Part::Text { text: t.into() }],
            model: None,
            provider: None,
            usage: None,
        }
    }

    fn history(n: usize) -> Vec<Message> {
        (0..n)
            .map(|i| {
                if i % 2 == 0 {
                    Message::user(&format!("q{i}"))
                } else {
                    reply(&format!("a{i}"))
                }
            })
            .collect()
    }

    #[test]
    fn layers_apply_in_order_for_a_real_request() {
        let mut s = Settings::default();
        s.behavior.params = Params {
            temperature: Some(0.1),
            max_tokens: Some(100),
            ..Default::default()
        };
        let p = Provider {
            params: Params {
                temperature: Some(0.4),
                ..Default::default()
            },
            models: vec![ModelCfg {
                id: "m".into(),
                params: Params {
                    max_tokens: Some(900),
                    ..Default::default()
                },
                ..Default::default()
            }],
            ..Default::default()
        };
        let conv = Conversation {
            params: Params {
                temperature: Some(0.9),
                ..Default::default()
            },
            ..Default::default()
        };
        let out = prepare(
            &s,
            &p,
            "m",
            &conv,
            history(1),
            &Params {
                stream: Some(false),
                ..Default::default()
            },
        );
        assert_eq!(
            (
                out.resolved.sampling.temperature,
                out.resolved.sampling.max_tokens,
                out.resolved.stream
            ),
            (Some(0.9), Some(900), false)
        );
        let other = prepare(
            &s,
            &p,
            "unknown",
            &Conversation::default(),
            history(1),
            &Params::default(),
        );
        assert_eq!(
            (
                other.resolved.sampling.temperature,
                other.resolved.sampling.max_tokens
            ),
            (Some(0.4), Some(100))
        );
    }

    #[test]
    fn instructions_follow_mode() {
        let mut s = Settings::default();
        s.prompts.system = "Global.".into();
        s.prompts.presets = vec![
            Preset {
                id: "a".into(),
                name: "A".into(),
                text: "Preset A.".into(),
            },
            Preset {
                id: "b".into(),
                name: "B".into(),
                text: "Preset B.".into(),
            },
        ];
        s.prompts.active = "a".into();
        s.behavior.style = Style::Concise;
        let mut c = Conversation::default();
        assert_eq!(
            system_prompt(&s, &c),
            format!("Global.\n\nPreset A.\n\n{}", Style::Concise.instruction())
        );
        s.behavior.style = Style::Default;
        c.instructions = ConvInstructions {
            mode: InstrMode::Preset,
            preset: "b".into(),
            text: String::new(),
        };
        assert_eq!(system_prompt(&s, &c), "Global.\n\nPreset B.");
        c.instructions.mode = InstrMode::Custom;
        c.instructions.text = "Only French.".into();
        assert_eq!(system_prompt(&s, &c), "Global.\n\nOnly French.");
        c.instructions.mode = InstrMode::None;
        assert_eq!(system_prompt(&s, &c), "Global.");
        assert_eq!(active_instruction(&s, &c).0, "");
    }

    #[test]
    fn history_limit_and_context_fit() {
        let mut s = Settings::default();
        s.behavior.history_limit = 3;
        let p = Provider::default();
        let out = prepare(
            &s,
            &p,
            "m",
            &Conversation::default(),
            history(7),
            &Params::default(),
        );
        // 3 earlier messages + the new one would start with an assistant turn, so one more is dropped.
        assert_eq!(out.messages.len(), 3);
        assert_eq!(out.messages[0].role, Role::User);
        assert_eq!(out.dropped, 4);

        s.behavior.history_limit = 0;
        let small = Provider {
            models: vec![ModelCfg {
                id: "m".into(),
                own: crate::config::Facts {
                    context: Some(crate::config::Tokens {
                        value: 60,
                        source: crate::config::Source::User,
                        checked: None,
                    }),
                    ..Default::default()
                },
                params: Params {
                    max_tokens: Some(20),
                    ..Default::default()
                },
                ..Default::default()
            }],
            ..Default::default()
        };
        let out = prepare(
            &s,
            &small,
            "m",
            &Conversation::default(),
            history(9),
            &Params::default(),
        );
        assert!(out.messages.len() < 9 && out.dropped > 0);
        assert_eq!(out.messages.last().unwrap().text(), "q8");
        s.behavior.fit_context = false;
        assert_eq!(
            prepare(
                &s,
                &small,
                "m",
                &Conversation::default(),
                history(9),
                &Params::default()
            )
            .messages
            .len(),
            9
        );
    }
}
