//! One adapter per wire protocol. An adapter turns the neutral `ChatRequest` into that API's
//! request body and decodes its responses back into a neutral `Reply`. Adding a protocol means
//! adding a module here; the conversation engine and the UI do not change.

mod anthropic;
mod gemini;
mod openai;
mod responses;

use crate::chat::{ChatRequest, Protocol, Reply};
use crate::config::{Facts, Provider};
use serde::Serialize;
use serde_json::Value;

pub(crate) use anthropic::to_part as anthropic_part;

#[derive(Serialize, ts_rs::TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    /// Only what this model list reported; everything else stays unknown.
    pub facts: Facts,
}

/// A model list as returned by an adapter: first entry per id, so one id never becomes two rows
/// with different facts.
pub(crate) fn dedupe(list: Vec<ModelInfo>) -> Vec<ModelInfo> {
    let mut seen = std::collections::HashSet::new();
    list.into_iter()
        .filter(|m| seen.insert(m.id.clone()))
        .collect()
}

/// Which `Sampling` fields a protocol actually sends. The UI shows the rest as "not sent".
#[derive(Serialize, ts_rs::TS, Clone, Copy, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Supports {
    pub temperature: bool,
    pub top_p: bool,
    pub max_tokens: bool,
    pub frequency_penalty: bool,
    pub presence_penalty: bool,
    pub reasoning_effort: bool,
    pub model_discovery: bool,
}

pub trait Adapter: Sync {
    fn protocol(&self) -> Protocol;
    /// Used when the provider leaves the base URL empty; "" means the user must supply one.
    fn default_base(&self) -> &'static str;
    fn chat_url(&self, base: &str, model: &str, stream: bool) -> String;
    fn models_url(&self, base: &str) -> String;
    /// (header name, prefix) used by `AuthKind::Default`.
    fn default_auth(&self) -> (&'static str, &'static str);
    fn supports(&self) -> Supports;
    /// Protocol headers such as an API version.
    fn headers(&self, _p: &Provider, _model: &str) -> Vec<(String, String)> {
        vec![]
    }
    fn body(&self, p: &Provider, req: &ChatRequest) -> Value;
    fn decoder(&self) -> Box<dyn Decoder>;
    /// Decodes a whole (non-streamed) response.
    fn decode_full(&self, body: &Value, reply: &mut Reply) -> Result<(), String>;
    fn models(&self, body: &Value) -> Vec<ModelInfo>;
    fn error_message(&self, body: &Value) -> Option<String> {
        body["error"]["message"]
            .as_str()
            .or(body["error"].as_str())
            .or(body["message"].as_str())
            .or(body["detail"].as_str())
            .map(str::to_string)
    }
}

pub trait Decoder: Send {
    /// Applies one streamed event and returns text to show, if any.
    fn event(&mut self, data: &Value, reply: &mut Reply) -> Result<Option<String>, String>;
    fn finish(&mut self, _reply: &mut Reply) {}
}

pub fn get(p: Protocol) -> &'static dyn Adapter {
    match p {
        Protocol::Openai => &openai::OpenAi,
        Protocol::Responses => &responses::Responses,
        Protocol::Anthropic => &anthropic::Anthropic,
        Protocol::Gemini => &gemini::Gemini,
    }
}

/// Merges `extra` fields into a request body last; a `null` value removes the field.
pub(crate) fn merge_extra(body: &mut Value, extra: &serde_json::Map<String, Value>) {
    if let Some(obj) = body.as_object_mut() {
        for (k, v) in extra {
            if v.is_null() {
                obj.remove(k);
            } else {
                obj.insert(k.clone(), v.clone());
            }
        }
    }
}

pub(crate) fn map_stop(s: &str) -> String {
    match s {
        "end_turn" | "stop" | "stop_sequence" | "STOP" | "completed" => "end",
        "max_tokens" | "length" | "MAX_TOKENS" | "max_output_tokens" => "max_tokens",
        "tool_use" | "tool_calls" | "function_call" => "tool_use",
        "refusal" | "content_filter" | "SAFETY" | "RECITATION" | "BLOCKLIST"
        | "PROHIBITED_CONTENT" | "SPII" => "refusal",
        other => return other.to_lowercase(),
    }
    .into()
}

#[cfg(test)]
pub(crate) mod testutil {
    use super::*;
    use crate::chat::{Message, Part, Role, Sampling};
    use serde_json::json;

    pub fn convo() -> Vec<Message> {
        vec![
            Message::user("Weather?"),
            Message {
                role: Role::Assistant,
                parts: vec![
                    Part::Text {
                        text: "Checking.".into(),
                    },
                    Part::ToolCall {
                        id: "c1".into(),
                        name: "weather".into(),
                        input: json!({"city": "Bandung"}),
                    },
                ],
                model: None,
                provider: None,
                usage: None,
                ..Default::default()
            },
            Message {
                role: Role::User,
                parts: vec![Part::ToolResult {
                    id: "c1".into(),
                    name: "weather".into(),
                    content: "21C".into(),
                    is_error: false,
                }],
                model: None,
                provider: None,
                usage: None,
                ..Default::default()
            },
            Message {
                role: Role::Assistant,
                parts: vec![
                    Part::Native {
                        protocol: Protocol::Anthropic,
                        value: json!({"type": "thinking", "thinking": "", "signature": "s"}),
                    },
                    Part::Text {
                        text: "21C.".into(),
                    },
                ],
                model: None,
                provider: None,
                usage: None,
                ..Default::default()
            },
            Message::user("Thanks"),
        ]
    }

    pub fn sampling() -> Sampling {
        Sampling {
            temperature: Some(0.3),
            top_p: Some(0.8),
            max_tokens: Some(500),
            frequency_penalty: Some(0.1),
            presence_penalty: Some(0.2),
            reasoning_effort: Some("high".into()),
            extra: json!({"seed": 7, "drop_me": null})
                .as_object()
                .unwrap()
                .clone(),
        }
    }

    /// Feeds SSE payloads through a decoder the way the network layer does.
    pub fn run(a: &dyn Adapter, events: &[Value]) -> (Reply, String) {
        let mut d = a.decoder();
        let mut r = Reply::default();
        let mut shown = String::new();
        for e in events {
            if let Some(t) = d.event(e, &mut r).unwrap() {
                shown.push_str(&t);
            }
        }
        d.finish(&mut r);
        (r, shown)
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;
    use crate::chat::{ChatRequest, Message, Part, Sampling};
    use serde_json::json;

    fn body(a: &dyn Adapter) -> Value {
        let mut m = Message::user("What is this?");
        m.parts.push(Part::Image {
            media_type: "image/png".into(),
            data: "iVBOR".into(),
        });
        let msgs = [m];
        let s = Sampling::default();
        let req = ChatRequest {
            tools: &[],
            model: "m",
            system: "",
            messages: &msgs,
            sampling: &s,
            stream: false,
        };
        a.body(&Provider::default(), &req)
    }

    #[test]
    fn each_protocol_sends_an_image_in_its_own_format() {
        let o = body(&openai::OpenAi);
        assert_eq!(
            o["messages"][0]["content"],
            json!([
                {"type": "text", "text": "What is this?"},
                {"type": "image_url", "image_url": {"url": "data:image/png;base64,iVBOR"}}
            ])
        );
        let r = body(&responses::Responses);
        assert_eq!(
            r["input"][0]["content"][1],
            json!({"type": "input_image", "image_url": "data:image/png;base64,iVBOR"})
        );
        let a = body(&anthropic::Anthropic);
        assert_eq!(
            a["messages"][0]["content"][1],
            json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "iVBOR"}})
        );
        let g = body(&gemini::Gemini);
        assert_eq!(
            g["contents"][0]["parts"][1],
            json!({"inlineData": {"mimeType": "image/png", "data": "iVBOR"}})
        );
        // Without images, Chat Completions keeps the plain string form.
        let plain = [Message::user("hi")];
        let s = Sampling::default();
        let req = ChatRequest {
            tools: &[],
            model: "m",
            system: "",
            messages: &plain,
            sampling: &s,
            stream: false,
        };
        assert_eq!(
            openai::OpenAi.body(&Provider::default(), &req)["messages"][0]["content"],
            json!("hi")
        );
    }
}

#[cfg(test)]
mod tool_tests {
    use super::*;
    use crate::chat::{ChatRequest, Message, Sampling, Tool};
    use serde_json::json;

    #[test]
    fn each_protocol_sends_tools_in_its_own_format_and_none_by_default() {
        let tools = [Tool {
            name: "delegate".into(),
            description: "Hand off a task.".into(),
            schema: json!({"type": "object", "properties": {"task": {"type": "string"}}, "required": ["task"]}),
        }];
        let msgs = [Message::user("hi")];
        let s = Sampling::default();
        let body = |a: &dyn Adapter, tools: &[Tool]| {
            a.body(
                &Provider::default(),
                &ChatRequest {
                    tools,
                    model: "m",
                    system: "",
                    messages: &msgs,
                    sampling: &s,
                    stream: false,
                },
            )
        };
        let schema = &tools[0].schema;
        assert_eq!(
            body(&openai::OpenAi, &tools)["tools"],
            json!([{"type": "function", "function": {"name": "delegate", "description": "Hand off a task.", "parameters": schema}}])
        );
        assert_eq!(
            body(&responses::Responses, &tools)["tools"],
            json!([{"type": "function", "name": "delegate", "description": "Hand off a task.", "parameters": schema}])
        );
        assert_eq!(
            body(&anthropic::Anthropic, &tools)["tools"],
            json!([{"name": "delegate", "description": "Hand off a task.", "input_schema": schema}])
        );
        assert_eq!(
            body(&gemini::Gemini, &tools)["tools"],
            json!([{"functionDeclarations": [{"name": "delegate", "description": "Hand off a task.", "parameters": schema}]}])
        );
        for a in [
            &openai::OpenAi as &dyn Adapter,
            &responses::Responses,
            &anthropic::Anthropic,
            &gemini::Gemini,
        ] {
            assert!(body(a, &[]).get("tools").is_none(), "{:?}", a.protocol());
        }
    }
}
