//! OpenAI Responses API (`POST {base}/responses`).

use super::{map_stop, merge_extra, openai::OpenAi, Adapter, Decoder, ModelInfo, Supports};
use crate::chat::{ChatRequest, Part, Protocol, Reply, Role};
use crate::config::Provider;
use serde_json::{json, Value};

pub struct Responses;

fn input(msgs: &[crate::chat::Message]) -> Vec<Value> {
    let mut out = vec![];
    for m in msgs {
        let (role, kind) = if m.role == Role::User {
            ("user", "input_text")
        } else {
            ("assistant", "output_text")
        };
        let text = m.text();
        let mut content = vec![];
        if !text.is_empty() {
            content.push(json!({"type": kind, "text": text}));
        }
        for p in &m.parts {
            if let Part::Image { media_type, data } = p {
                content.push(json!({"type": "input_image", "image_url": format!("data:{media_type};base64,{data}")}));
            }
        }
        if !content.is_empty() {
            out.push(json!({"role": role, "content": content}));
        }
        for p in &m.parts {
            match p {
                Part::ToolCall { id, name, input } => out.push(json!({"type": "function_call", "call_id": id, "name": name, "arguments": input.to_string()})),
                Part::ToolResult { id, content, .. } => out.push(json!({"type": "function_call_output", "call_id": id, "output": content})),
                Part::Native { protocol: Protocol::Responses, value } => out.push(value.clone()),
                _ => {}
            }
        }
    }
    out
}

fn call(item: &Value) -> Option<Part> {
    (item["type"] == "function_call").then(|| Part::ToolCall {
        id: item["call_id"].as_str().unwrap_or("").into(),
        name: item["name"].as_str().unwrap_or("").into(),
        input: serde_json::from_str(item["arguments"].as_str().unwrap_or("{}"))
            .unwrap_or(json!({})),
    })
}

fn finish_response(r: &Value, reply: &mut Reply) {
    reply.model = r["model"].as_str().map(Into::into).or(reply.model.take());
    reply.usage.input = r["usage"]["input_tokens"].as_u64();
    reply.usage.output = r["usage"]["output_tokens"].as_u64();
    let has_calls = reply
        .parts
        .iter()
        .any(|p| matches!(p, Part::ToolCall { .. }));
    reply.stop = Some(match r["status"].as_str() {
        Some("incomplete") => map_stop(
            r["incomplete_details"]["reason"]
                .as_str()
                .unwrap_or("incomplete"),
        ),
        _ if has_calls => "tool_use".into(),
        _ => "end".into(),
    });
    reply.done = true;
}

impl Adapter for Responses {
    fn protocol(&self) -> Protocol {
        Protocol::Responses
    }
    fn default_base(&self) -> &'static str {
        "https://api.openai.com/v1"
    }
    fn chat_url(&self, base: &str, _model: &str, _stream: bool) -> String {
        format!("{base}/responses")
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
            frequency_penalty: false,
            presence_penalty: false,
            reasoning_effort: true,
            model_discovery: true,
        }
    }
    fn body(&self, _p: &Provider, req: &ChatRequest) -> Value {
        let s = req.sampling;
        // store=false: Lumen keeps the history itself, so the provider need not keep a copy.
        let mut b = json!({"model": req.model, "input": input(req.messages), "stream": req.stream, "store": false});
        if !req.system.is_empty() {
            b["instructions"] = json!(req.system);
        }
        if let Some(v) = s.temperature {
            b["temperature"] = json!(v);
        }
        if let Some(v) = s.top_p {
            b["top_p"] = json!(v);
        }
        if let Some(v) = s.max_tokens {
            b["max_output_tokens"] = json!(v);
        }
        if let Some(e) = &s.reasoning_effort {
            b["reasoning"] = json!({"effort": e});
        }
        if !req.tools.is_empty() {
            b["tools"] = req.tools.iter().map(|t| json!({"type": "function", "name": t.name, "description": t.description, "parameters": t.schema})).collect();
        }
        merge_extra(&mut b, &s.extra);
        b
    }
    fn decoder(&self) -> Box<dyn Decoder> {
        Box::new(Dec)
    }
    fn decode_full(&self, body: &Value, reply: &mut Reply) -> Result<(), String> {
        let Some(output) = body["output"].as_array() else {
            return Err("no output array".into());
        };
        for item in output {
            if item["type"] == "message" {
                for c in item["content"].as_array().into_iter().flatten() {
                    if c["type"] == "output_text" {
                        reply.push_text(c["text"].as_str().unwrap_or(""));
                    }
                }
            } else if let Some(p) = call(item) {
                reply.parts.push(p);
            }
        }
        finish_response(body, reply);
        Ok(())
    }
    fn models(&self, body: &Value) -> Vec<ModelInfo> {
        OpenAi.models(body)
    }
}

struct Dec;

impl Decoder for Dec {
    fn event(&mut self, ev: &Value, reply: &mut Reply) -> Result<Option<String>, String> {
        match ev["type"].as_str().unwrap_or("") {
            "response.created" => reply.model = ev["response"]["model"].as_str().map(Into::into),
            "response.output_text.delta" => {
                let t = ev["delta"].as_str().unwrap_or("");
                reply.push_text(t);
                return Ok(Some(t.to_string()));
            }
            "response.output_item.done" => {
                if let Some(p) = call(&ev["item"]) {
                    reply.parts.push(p);
                }
            }
            "response.completed" | "response.incomplete" => finish_response(&ev["response"], reply),
            "response.failed" => {
                return Err(ev["response"]["error"]["message"]
                    .as_str()
                    .unwrap_or("the response failed")
                    .into())
            }
            "error" => {
                return Err(ev["message"]
                    .as_str()
                    .or(ev["error"]["message"].as_str())
                    .unwrap_or("the provider reported an error")
                    .into())
            }
            _ => {}
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{convo, run, sampling};
    use super::*;

    #[test]
    fn body_uses_input_items_and_instructions() {
        let s = sampling();
        let msgs = convo();
        let req = ChatRequest {
            tools: &[],
            model: "gpt-x",
            system: "Sys",
            messages: &msgs,
            sampling: &s,
            stream: false,
        };
        let b = Responses.body(&Provider::default(), &req);
        assert_eq!(b["instructions"], "Sys");
        assert_eq!(b["store"], false);
        assert_eq!(
            b["input"][0],
            json!({"role": "user", "content": [{"type": "input_text", "text": "Weather?"}]})
        );
        assert_eq!(b["input"][2]["type"], "function_call");
        assert_eq!(
            b["input"][3],
            json!({"type": "function_call_output", "call_id": "c1", "output": "21C"})
        );
        assert_eq!(
            (
                b["max_output_tokens"].as_u64(),
                b["reasoning"]["effort"].as_str()
            ),
            (Some(500), Some("high"))
        );
        assert!(b.get("frequency_penalty").is_none() && b.get("max_tokens").is_none());
    }

    #[test]
    fn decodes_stream_and_full() {
        let evs = [
            json!({"type": "response.created", "response": {"model": "gpt-x"}}),
            json!({"type": "response.output_text.delta", "delta": "O"}),
            json!({"type": "response.output_text.delta", "delta": "K"}),
            json!({"type": "response.completed", "response": {"status": "completed", "usage": {"input_tokens": 4, "output_tokens": 1}}}),
        ];
        let (r, shown) = run(&Responses, &evs);
        assert_eq!(
            (shown.as_str(), r.done, r.stop.as_deref(), r.usage.output),
            ("OK", true, Some("end"), Some(1))
        );
        let mut d = Responses.decoder();
        assert!(d
            .event(
                &json!({"type": "response.failed", "response": {"error": {"message": "bad"}}}),
                &mut Reply::default()
            )
            .is_err());
        let mut f = Reply::default();
        Responses
            .decode_full(&json!({"status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"}, "output": [{"type": "message", "content": [{"type": "output_text", "text": "Hi"}]}, {"type": "function_call", "call_id": "k", "name": "n", "arguments": "{}"}]}), &mut f)
            .unwrap();
        assert_eq!(
            (f.text(), f.stop.as_deref(), f.parts.len()),
            ("Hi".into(), Some("max_tokens"), 2)
        );
    }
}
