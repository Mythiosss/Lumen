//! Anthropic Messages API (`POST /v1/messages`).

use super::{map_stop, merge_extra, Adapter, Decoder, ModelInfo, Supports};
use crate::chat::{ChatRequest, Part, Protocol, Reply, Role};
use crate::config::{Fact, Facts, Provider, Tokens};
use serde_json::{json, Value};
use std::collections::HashMap;

const API_VERSION: &str = "2026-10-21";
const OFFICIAL: &str = "https://api.anthropic.com";
// Models that accept the server-side refusal fallback on the first-party API.
const FALLBACK_MODELS: [&str; 3] = ["claude-opus-5-5", "claude-sonnet-5-5", "claude-fable-5-2"];

pub struct Anthropic;

fn official(p: &Provider) -> bool {
    p.endpoint.is_empty() && (p.base_url.is_empty() || p.base_url == OFFICIAL)
}

fn blocks(parts: &[Part]) -> Vec<Value> {
    parts
        .iter()
        .filter_map(|p| match p {
            Part::Text { text } if text.is_empty() => None,
            Part::Text { text } => Some(json!({"type": "text", "text": text})),
            Part::ToolCall { id, name, input } => Some(json!({"type": "tool_use", "id": id, "name": name, "input": input})),
            Part::ToolResult { id, content, is_error, .. } => Some(json!({"type": "tool_result", "tool_use_id": id, "content": content, "is_error": is_error})),
            Part::Image { media_type, data } => Some(json!({"type": "image", "source": {"type": "base64", "media_type": media_type, "data": data}})),
            Part::Native { protocol: Protocol::Anthropic, value } => Some(value.clone()),
            Part::Native { .. } => None,
        })
        .collect()
}

pub(crate) fn to_part(b: Value) -> Part {
    match b["type"].as_str() {
        Some("text") => Part::Text {
            text: b["text"].as_str().unwrap_or("").into(),
        },
        Some("tool_use") => Part::ToolCall {
            id: b["id"].as_str().unwrap_or("").into(),
            name: b["name"].as_str().unwrap_or("").into(),
            input: b["input"].clone(),
        },
        // Thinking, redacted thinking and server tool blocks go back to Anthropic unchanged.
        _ => Part::Native {
            protocol: Protocol::Anthropic,
            value: b,
        },
    }
}

impl Adapter for Anthropic {
    fn protocol(&self) -> Protocol {
        Protocol::Anthropic
    }
    fn default_base(&self) -> &'static str {
        OFFICIAL
    }
    fn chat_url(&self, base: &str, _model: &str, _stream: bool) -> String {
        format!("{base}/v1/messages")
    }
    fn models_url(&self, base: &str) -> String {
        format!("{base}/v1/models?limit=1000")
    }
    fn default_auth(&self) -> (&'static str, &'static str) {
        ("x-api-key", "")
    }
    fn supports(&self) -> Supports {
        // API version 2026-10-21 rejects temperature, top_p and top_k on every model.
        Supports {
            temperature: false,
            top_p: false,
            max_tokens: true,
            frequency_penalty: false,
            presence_penalty: false,
            reasoning_effort: true,
            model_discovery: true,
        }
    }
    fn headers(&self, p: &Provider, model: &str) -> Vec<(String, String)> {
        let mut h = vec![("anthropic-version".to_string(), API_VERSION.to_string())];
        if official(p) && FALLBACK_MODELS.contains(&model) {
            h.push((
                "anthropic-beta".into(),
                "server-side-fallback-2026-07-01".into(),
            ));
        }
        h
    }
    fn body(&self, p: &Provider, req: &ChatRequest) -> Value {
        let messages: Vec<Value> = req
            .messages
            .iter()
            .map(|m| {
                let mut content = blocks(&m.parts);
                if content.is_empty() {
                    content.push(json!({"type": "text", "text": "(empty)"}));
                }
                json!({"role": if m.role == Role::User { "user" } else { "assistant" }, "content": content})
            })
            .collect();
        let mut b = json!({"model": req.model, "max_tokens": req.sampling.max_tokens.unwrap_or(32000), "messages": messages});
        if req.stream {
            b["stream"] = json!(true);
        }
        if !req.system.is_empty() {
            b["system"] = json!(req.system);
        }
        if let Some(e) = &req.sampling.reasoning_effort {
            b["output_config"] = json!({"effort": if e == "minimal" { "low" } else { e }});
        }
        if official(p) && FALLBACK_MODELS.contains(&req.model) {
            b["fallbacks"] = json!("default");
        }
        if !req.tools.is_empty() {
            b["tools"] = req.tools.iter().map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.schema})).collect();
        }
        merge_extra(&mut b, &req.sampling.extra);
        b
    }
    fn decoder(&self) -> Box<dyn Decoder> {
        Box::new(Dec::default())
    }
    fn decode_full(&self, body: &Value, reply: &mut Reply) -> Result<(), String> {
        let Some(content) = body["content"].as_array() else {
            return Err("no content array".into());
        };
        reply.parts = content.iter().cloned().map(to_part).collect();
        reply.model = body["model"].as_str().map(Into::into);
        reply.stop = body["stop_reason"].as_str().map(map_stop);
        reply.usage.input = body["usage"]["input_tokens"].as_u64();
        reply.usage.output = body["usage"]["output_tokens"].as_u64();
        reply.done = true;
        Ok(())
    }
    fn models(&self, body: &Value) -> Vec<ModelInfo> {
        body["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| {
                let id = m["id"].as_str()?.to_string();
                // capabilities.<name>.supported per the Models API; tools and streaming are not reported.
                let cap = |k: &str| {
                    m["capabilities"][k]["supported"]
                        .as_bool()
                        .and_then(Fact::reported)
                };
                Some(ModelInfo {
                    name: m["display_name"].as_str().unwrap_or(&id).to_string(),
                    facts: Facts {
                        context: Tokens::reported(&m["max_input_tokens"]),
                        image_input: cap("image_input"),
                        structured: cap("structured_outputs"),
                        ..Default::default()
                    },
                    id,
                })
            })
            .collect()
    }
}

/// Rebuilds content blocks by index, keeping every block whole (thinking signatures included).
#[derive(Default)]
struct Dec {
    blocks: Vec<Value>,
    partial_json: HashMap<usize, String>,
}

impl Decoder for Dec {
    fn event(&mut self, ev: &Value, reply: &mut Reply) -> Result<Option<String>, String> {
        let index = ev["index"].as_u64().unwrap_or(0) as usize;
        match ev["type"].as_str().unwrap_or("") {
            "message_start" => {
                reply.model = ev["message"]["model"].as_str().map(Into::into);
                reply.usage.input = ev["message"]["usage"]["input_tokens"].as_u64();
            }
            "content_block_start" => {
                if self.blocks.len() <= index {
                    self.blocks.resize(index + 1, Value::Null);
                }
                self.blocks[index] = ev["content_block"].clone();
            }
            "content_block_delta" => {
                let d = &ev["delta"];
                let Some(block) = self.blocks.get_mut(index) else {
                    return Ok(None);
                };
                let append = |block: &mut Value, field: &str, s: &str| {
                    let cur = block[field].as_str().unwrap_or("").to_string();
                    block[field] = json!(cur + s);
                };
                match d["type"].as_str().unwrap_or("") {
                    "text_delta" => {
                        let t = d["text"].as_str().unwrap_or("");
                        append(block, "text", t);
                        return Ok(Some(t.to_string()));
                    }
                    "thinking_delta" => {
                        append(block, "thinking", d["thinking"].as_str().unwrap_or(""))
                    }
                    "signature_delta" => block["signature"] = d["signature"].clone(),
                    "citations_delta" => {
                        if !block["citations"].is_array() {
                            block["citations"] = json!([]);
                        }
                        if let Some(c) = block["citations"].as_array_mut() {
                            c.push(d["citation"].clone());
                        }
                    }
                    "input_json_delta" => self
                        .partial_json
                        .entry(index)
                        .or_default()
                        .push_str(d["partial_json"].as_str().unwrap_or("")),
                    _ => {}
                }
            }
            "content_block_stop" => {
                if let (Some(raw), Some(block)) =
                    (self.partial_json.remove(&index), self.blocks.get_mut(index))
                {
                    block["input"] = serde_json::from_str(&raw).unwrap_or(json!({}));
                }
            }
            "message_delta" => {
                if let Some(r) = ev["delta"]["stop_reason"].as_str() {
                    reply.stop = Some(map_stop(r));
                }
                if let Some(o) = ev["usage"]["output_tokens"].as_u64() {
                    reply.usage.output = Some(o);
                }
            }
            "message_stop" => reply.done = true,
            "error" => {
                return Err(ev["error"]["message"]
                    .as_str()
                    .unwrap_or("unknown error")
                    .to_string())
            }
            _ => {}
        }
        Ok(None)
    }

    fn finish(&mut self, reply: &mut Reply) {
        reply.parts = self
            .blocks
            .drain(..)
            .filter(|b| !b.is_null())
            .map(to_part)
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{convo, run, sampling};
    use super::*;
    use crate::config::Source;

    fn provider() -> Provider {
        Provider {
            protocol: Protocol::Anthropic,
            ..Default::default()
        }
    }

    #[test]
    fn body_keeps_native_blocks_and_skips_unsupported_sampling() {
        let s = sampling();
        let msgs = convo();
        let req = ChatRequest {
            tools: &[],
            model: "claude-opus-5-5",
            system: "Be brief.",
            messages: &msgs,
            sampling: &s,
            stream: true,
        };
        let b = Anthropic.body(&provider(), &req);
        assert_eq!(b["max_tokens"], 500);
        assert_eq!(b["system"], "Be brief.");
        assert_eq!(b["output_config"]["effort"], "high");
        assert_eq!(b["fallbacks"], "default");
        assert_eq!(b["seed"], 7);
        assert!(
            b.get("drop_me").is_none()
                && b.get("temperature").is_none()
                && b.get("top_p").is_none()
        );
        assert_eq!(
            b["messages"][1]["content"][1],
            json!({"type": "tool_use", "id": "c1", "name": "weather", "input": {"city": "Bandung"}})
        );
        assert_eq!(b["messages"][2]["content"][0]["tool_use_id"], "c1");
        assert_eq!(b["messages"][3]["content"][0]["signature"], "s");
        let proxied = Provider {
            base_url: "https://gateway.example".into(),
            ..provider()
        };
        assert!(Anthropic.body(&proxied, &req).get("fallbacks").is_none());
        assert_eq!(Anthropic.headers(&proxied, "claude-opus-5-5").len(), 1);
        assert_eq!(Anthropic.headers(&provider(), "claude-opus-5-5").len(), 2);
    }

    #[test]
    fn decodes_stream_with_thinking_and_tool_use() {
        let evs = [
            json!({"type": "message_start", "message": {"model": "claude-opus-5-5", "usage": {"input_tokens": 12}}}),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "sig"}}),
            json!({"type": "content_block_start", "index": 1, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "Hel"}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "lo"}}),
            json!({"type": "content_block_start", "index": 2, "content_block": {"type": "tool_use", "id": "t", "name": "f", "input": {}}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "{\"a\":"}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "1}"}}),
            json!({"type": "content_block_stop", "index": 2}),
            json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}, "usage": {"output_tokens": 9}}),
            json!({"type": "message_stop"}),
        ];
        let (r, shown) = run(&Anthropic, &evs);
        assert_eq!(shown, "Hello");
        assert!(r.done);
        assert_eq!(
            (r.stop.as_deref(), r.usage.input, r.usage.output),
            (Some("tool_use"), Some(12), Some(9))
        );
        assert_eq!(
            r.parts[0],
            Part::Native {
                protocol: Protocol::Anthropic,
                value: json!({"type": "thinking", "thinking": "", "signature": "sig"})
            }
        );
        assert_eq!(
            r.parts[1],
            Part::Text {
                text: "Hello".into()
            }
        );
        assert_eq!(
            r.parts[2],
            Part::ToolCall {
                id: "t".into(),
                name: "f".into(),
                input: json!({"a": 1})
            }
        );
        let mut d = Anthropic.decoder();
        assert!(d
            .event(
                &json!({"type": "error", "error": {"message": "Overloaded"}}),
                &mut Reply::default()
            )
            .unwrap_err()
            .contains("Overloaded"));
    }

    #[test]
    fn decodes_full_response_and_models() {
        let mut r = Reply::default();
        Anthropic.decode_full(&json!({"model": "m", "content": [{"type": "text", "text": "OK"}], "stop_reason": "end_turn", "usage": {"input_tokens": 1, "output_tokens": 2}}), &mut r).unwrap();
        assert_eq!(
            (r.text(), r.stop.as_deref(), r.done),
            ("OK".into(), Some("end"), true)
        );
        assert!(Anthropic
            .decode_full(&json!({"choices": []}), &mut Reply::default())
            .is_err());
        let m = Anthropic.models(&json!({"data": [
            {"id": "claude-opus-5-5", "display_name": "Claude Opus 5.5", "max_input_tokens": 1000000,
             "capabilities": {"image_input": {"supported": true}, "structured_outputs": {"supported": false}}},
            {"id": "old", "max_input_tokens": 0, "capabilities": null},
        ]}));
        let f = &m[0].facts;
        assert_eq!(
            (m[0].name.as_str(), f.context.as_ref().map(|t| t.value)),
            ("Claude Opus 5.5", Some(1000000))
        );
        assert_eq!(
            f.image_input.as_ref().map(|x| (x.value, x.source)),
            Some((true, Source::Provider))
        );
        assert_eq!(
            f.structured.as_ref().map(|x| x.value),
            Some(false),
            "a reported \"no\" is kept"
        );
        assert!(
            f.tools.is_none() && f.streaming.is_none(),
            "not in the Models API: unknown"
        );
        assert_eq!(
            m[1].facts,
            Facts::default(),
            "0 and null capabilities are unknown"
        );
    }
}
