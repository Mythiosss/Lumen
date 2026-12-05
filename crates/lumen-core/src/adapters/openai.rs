//! OpenAI Chat Completions (`POST {base}/chat/completions`), the format most other services copy:
//! OpenRouter, DeepSeek, Groq, Together, Fireworks, SiliconFlow, Ollama, LM Studio, vLLM and more.

use super::{map_stop, merge_extra, Adapter, Decoder, ModelInfo, Supports};
use crate::chat::{ChatRequest, Part, Protocol, Reply, Role};
use crate::config::Provider;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub struct OpenAi;

fn official(p: &Provider) -> bool {
    p.base_url.contains("api.openai.com") || p.endpoint.contains("api.openai.com")
}

pub(super) fn messages(system: &str, msgs: &[crate::chat::Message]) -> Vec<Value> {
    let mut out = vec![];
    if !system.is_empty() {
        out.push(json!({"role": "system", "content": system}));
    }
    for m in msgs {
        let text = m.text();
        match m.role {
            Role::User => {
                for p in &m.parts {
                    if let Part::ToolResult { id, content, .. } = p {
                        out.push(json!({"role": "tool", "tool_call_id": id, "content": content}));
                    }
                }
                if !text.is_empty() {
                    out.push(json!({"role": "user", "content": text}));
                }
            }
            Role::Assistant => {
                let calls: Vec<Value> = m
                    .parts
                    .iter()
                    .filter_map(|p| match p {
                        Part::ToolCall { id, name, input } => Some(json!({"id": id, "type": "function", "function": {"name": name, "arguments": input.to_string()}})),
                        _ => None,
                    })
                    .collect();
                let mut msg = json!({"role": "assistant", "content": if text.is_empty() && !calls.is_empty() { Value::Null } else { json!(text) }});
                if !calls.is_empty() {
                    msg["tool_calls"] = json!(calls);
                }
                out.push(msg);
            }
        }
    }
    out
}

impl Adapter for OpenAi {
    fn protocol(&self) -> Protocol {
        Protocol::Openai
    }
    fn default_base(&self) -> &'static str {
        ""
    }
    fn chat_url(&self, base: &str, _model: &str, _stream: bool) -> String {
        format!("{base}/chat/completions")
    }
    fn models_url(&self, base: &str) -> String {
        format!("{base}/models")
    }
    fn default_auth(&self) -> (&'static str, &'static str) {
        ("Authorization", "Bearer")
    }
    fn supports(&self) -> Supports {
        Supports {
            temperature: true,
            top_p: true,
            max_tokens: true,
            frequency_penalty: true,
            presence_penalty: true,
            reasoning_effort: true,
            model_discovery: true,
        }
    }
    fn body(&self, p: &Provider, req: &ChatRequest) -> Value {
        let s = req.sampling;
        let mut b = json!({"model": req.model, "messages": messages(req.system, req.messages), "stream": req.stream});
        let mut set = |k: &str, v: Option<Value>| {
            if let Some(v) = v {
                b[k] = v;
            }
        };
        set("temperature", s.temperature.map(Value::from));
        set("top_p", s.top_p.map(Value::from));
        set("frequency_penalty", s.frequency_penalty.map(Value::from));
        set("presence_penalty", s.presence_penalty.map(Value::from));
        set(
            "reasoning_effort",
            s.reasoning_effort.clone().map(Value::from),
        );
        // OpenAI itself wants max_completion_tokens; compatible servers mostly only know max_tokens.
        set(
            if official(p) {
                "max_completion_tokens"
            } else {
                "max_tokens"
            },
            s.max_tokens.map(Value::from),
        );
        merge_extra(&mut b, &s.extra);
        b
    }
    fn decoder(&self) -> Box<dyn Decoder> {
        Box::new(Dec::default())
    }
    fn decode_full(&self, body: &Value, reply: &mut Reply) -> Result<(), String> {
        let Some(choice) = body["choices"].get(0) else {
            return Err("no choices".into());
        };
        let msg = &choice["message"];
        if let Some(t) = msg["content"].as_str() {
            reply.push_text(t);
        }
        for c in msg["tool_calls"].as_array().into_iter().flatten() {
            let args = c["function"]["arguments"].as_str().unwrap_or("{}");
            reply.parts.push(Part::ToolCall {
                id: c["id"].as_str().unwrap_or("").into(),
                name: c["function"]["name"].as_str().unwrap_or("").into(),
                input: serde_json::from_str(args).unwrap_or(json!({})),
            });
        }
        reply.stop = choice["finish_reason"].as_str().map(map_stop);
        reply.model = body["model"].as_str().map(Into::into);
        usage(body, reply);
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
                // OpenRouter reports context_length, Groq context_window; OpenAI reports neither.
                let context = m["context_length"]
                    .as_u64()
                    .or(m["context_window"].as_u64());
                Some(ModelInfo {
                    name: m["name"].as_str().unwrap_or(&id).to_string(),
                    context,
                    id,
                })
            })
            .collect()
    }
}

fn usage(v: &Value, reply: &mut Reply) {
    let u = &v["usage"];
    if u.is_object() {
        reply.usage.input = u["prompt_tokens"].as_u64();
        reply.usage.output = u["completion_tokens"].as_u64();
    }
}

#[derive(Default)]
struct Dec {
    calls: BTreeMap<u64, (String, String, String)>,
}

impl Decoder for Dec {
    fn event(&mut self, data: &Value, reply: &mut Reply) -> Result<Option<String>, String> {
        if data.get("error").is_some_and(|e| !e.is_null()) {
            return Err(OpenAi
                .error_message(data)
                .unwrap_or_else(|| "the provider reported an error".into()));
        }
        if let Some(m) = data["model"].as_str() {
            reply.model = Some(m.into());
        }
        usage(data, reply);
        let choice = &data["choices"][0];
        let d = &choice["delta"];
        let mut shown = None;
        if let Some(t) = d["content"].as_str().filter(|t| !t.is_empty()) {
            reply.push_text(t);
            shown = Some(t.to_string());
        }
        for c in d["tool_calls"].as_array().into_iter().flatten() {
            let e = self
                .calls
                .entry(c["index"].as_u64().unwrap_or(0))
                .or_default();
            if let Some(id) = c["id"].as_str() {
                e.0 = id.into();
            }
            if let Some(n) = c["function"]["name"].as_str() {
                e.1.push_str(n);
            }
            e.2.push_str(c["function"]["arguments"].as_str().unwrap_or(""));
        }
        if let Some(r) = choice["finish_reason"].as_str() {
            reply.stop = Some(map_stop(r));
            reply.done = true;
        }
        Ok(shown)
    }

    fn finish(&mut self, reply: &mut Reply) {
        for (_, (id, name, args)) in std::mem::take(&mut self.calls) {
            reply.parts.push(Part::ToolCall {
                id,
                name,
                input: serde_json::from_str(&args).unwrap_or(json!({})),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{convo, run, sampling};
    use super::*;

    #[test]
    fn body_maps_roles_tools_and_sampling() {
        let s = sampling();
        let msgs = convo();
        let req = ChatRequest {
            model: "gpt-x",
            system: "Sys",
            messages: &msgs,
            sampling: &s,
            stream: true,
        };
        let p = Provider {
            base_url: "https://openrouter.ai/api/v1".into(),
            ..Default::default()
        };
        let b = OpenAi.body(&p, &req);
        let m = b["messages"].as_array().unwrap();
        assert_eq!(m[0], json!({"role": "system", "content": "Sys"}));
        assert_eq!(
            m[2]["tool_calls"][0]["function"],
            json!({"name": "weather", "arguments": "{\"city\":\"Bandung\"}"})
        );
        assert_eq!(
            m[3],
            json!({"role": "tool", "tool_call_id": "c1", "content": "21C"})
        );
        // The Anthropic thinking block is not sent to another protocol.
        assert_eq!(m[4], json!({"role": "assistant", "content": "21C."}));
        assert_eq!(
            (
                b["temperature"].as_f64(),
                b["max_tokens"].as_u64(),
                b["reasoning_effort"].as_str()
            ),
            (Some(0.3), Some(500), Some("high"))
        );
        assert!(b.get("max_completion_tokens").is_none() && b.get("drop_me").is_none());
        let official = Provider {
            base_url: "https://api.openai.com/v1".into(),
            ..Default::default()
        };
        assert_eq!(OpenAi.body(&official, &req)["max_completion_tokens"], 500);
    }

    #[test]
    fn decodes_stream_with_tool_calls_and_usage() {
        let evs = [
            json!({"model": "m1", "choices": [{"delta": {"role": "assistant", "content": ""}}]}),
            json!({"choices": [{"delta": {"content": "Hi"}}]}),
            json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "x", "function": {"name": "get", "arguments": "{\"q\""}}]}}]}),
            json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "function": {"arguments": ":1}"}}]}}]}),
            json!({"choices": [{"delta": {}, "finish_reason": "tool_calls"}]}),
            json!({"choices": [], "usage": {"prompt_tokens": 5, "completion_tokens": 3}}),
        ];
        let (r, shown) = run(&OpenAi, &evs);
        assert_eq!(shown, "Hi");
        assert!(r.done);
        assert_eq!(
            (
                r.stop.as_deref(),
                r.usage.input,
                r.usage.output,
                r.model.as_deref()
            ),
            (Some("tool_use"), Some(5), Some(3), Some("m1"))
        );
        assert_eq!(
            r.parts[1],
            Part::ToolCall {
                id: "x".into(),
                name: "get".into(),
                input: json!({"q": 1})
            }
        );
        let mut d = OpenAi.decoder();
        assert!(d
            .event(
                &json!({"error": {"message": "quota"}}),
                &mut Reply::default()
            )
            .unwrap_err()
            .contains("quota"));
    }

    #[test]
    fn decodes_full_response_and_models() {
        let mut r = Reply::default();
        OpenAi
            .decode_full(
                &json!({"choices": [{"message": {"content": "OK"}, "finish_reason": "length"}]}),
                &mut r,
            )
            .unwrap();
        assert_eq!(
            (r.text(), r.stop.as_deref()),
            ("OK".into(), Some("max_tokens"))
        );
        assert!(OpenAi
            .decode_full(&json!({"content": []}), &mut Reply::default())
            .is_err());
        let m = OpenAi.models(
            &json!({"data": [{"id": "a"}, {"id": "b", "name": "B", "context_length": 8192}]}),
        );
        assert_eq!(
            m[1],
            ModelInfo {
                id: "b".into(),
                name: "B".into(),
                context: Some(8192)
            }
        );
        assert_eq!(m[0].name, "a");
    }
}
