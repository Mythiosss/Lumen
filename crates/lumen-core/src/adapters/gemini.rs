//! Google Gemini API (`models/{model}:generateContent` and `:streamGenerateContent?alt=sse`).

use super::{map_stop, merge_extra, Adapter, Decoder, ModelInfo, Supports};
use crate::chat::{ChatRequest, Part, Protocol, Reply, Role};
use crate::config::{Facts, Provider, Tokens};
use serde_json::{json, Value};

pub struct Gemini;

fn model_path(model: &str) -> &str {
    model.strip_prefix("models/").unwrap_or(model)
}

impl Adapter for Gemini {
    fn protocol(&self) -> Protocol {
        Protocol::Gemini
    }
    fn default_base(&self) -> &'static str {
        "https://generativelanguage.googleapis.com/v1beta"
    }
    fn chat_url(&self, base: &str, model: &str, stream: bool) -> String {
        let m = model_path(model);
        if stream {
            format!("{base}/models/{m}:streamGenerateContent?alt=sse")
        } else {
            format!("{base}/models/{m}:generateContent")
        }
    }
    fn models_url(&self, base: &str) -> String {
        format!("{base}/models?pageSize=1000")
    }
    fn default_auth(&self) -> (&'static str, &'static str) {
        ("x-goog-api-key", "")
    }
    fn supports(&self) -> Supports {
        // Thinking controls differ between Gemini generations, so reasoning effort is not sent.
        Supports {
            temperature: true,
            top_p: true,
            max_tokens: true,
            frequency_penalty: true,
            presence_penalty: true,
            reasoning_effort: false,
            model_discovery: true,
        }
    }
    fn body(&self, _p: &Provider, req: &ChatRequest) -> Value {
        let contents: Vec<Value> = req
            .messages
            .iter()
            .filter_map(|m| {
                let parts: Vec<Value> = m
                    .parts
                    .iter()
                    .filter_map(|p| match p {
                        Part::Text { text } if !text.is_empty() => Some(json!({"text": text})),
                        Part::Image { media_type, data } => Some(json!({"inlineData": {"mimeType": media_type, "data": data}})),
                        Part::ToolCall { name, input, .. } => Some(json!({"functionCall": {"name": name, "args": input}})),
                        Part::ToolResult { name, content, .. } => Some(json!({"functionResponse": {"name": name, "response": {"content": content}}})),
                        Part::Native { protocol: Protocol::Gemini, value } => Some(value.clone()),
                        _ => None,
                    })
                    .collect();
                (!parts.is_empty()).then(|| json!({"role": if m.role == Role::User { "user" } else { "model" }, "parts": parts}))
            })
            .collect();
        let mut b = json!({"contents": contents});
        if !req.system.is_empty() {
            b["systemInstruction"] = json!({"parts": [{"text": req.system}]});
        }
        let s = req.sampling;
        let mut g = serde_json::Map::new();
        let mut put = |k: &str, v: Option<Value>| {
            if let Some(v) = v {
                g.insert(k.into(), v);
            }
        };
        put("temperature", s.temperature.map(Value::from));
        put("topP", s.top_p.map(Value::from));
        put("maxOutputTokens", s.max_tokens.map(Value::from));
        put("frequencyPenalty", s.frequency_penalty.map(Value::from));
        put("presencePenalty", s.presence_penalty.map(Value::from));
        if !g.is_empty() {
            b["generationConfig"] = Value::Object(g);
        }
        if !req.tools.is_empty() {
            let decls: Vec<Value> = req.tools.iter().map(|t| json!({"name": t.name, "description": t.description, "parameters": t.schema})).collect();
            b["tools"] = json!([{"functionDeclarations": decls}]);
        }
        merge_extra(&mut b, &s.extra);
        b
    }
    fn decoder(&self) -> Box<dyn Decoder> {
        Box::new(Dec { calls: 0 })
    }
    fn decode_full(&self, body: &Value, reply: &mut Reply) -> Result<(), String> {
        // generateContent returns one object; streamGenerateContent without alt=sse returns an array.
        let chunks: Vec<&Value> = match body.as_array() {
            Some(a) => a.iter().collect(),
            None => vec![body],
        };
        if !chunks
            .iter()
            .any(|c| c.get("candidates").is_some() || c.get("promptFeedback").is_some())
        {
            return Err("no candidates".into());
        }
        let mut d = Dec { calls: 0 };
        for c in chunks {
            d.event(c, reply)?;
        }
        reply.done = true;
        Ok(())
    }
    fn models(&self, body: &Value) -> Vec<ModelInfo> {
        body["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|m| {
                m["supportedGenerationMethods"]
                    .as_array()
                    .is_none_or(|a| a.iter().any(|x| x == "generateContent"))
            })
            .filter_map(|m| {
                let id = model_path(m["name"].as_str()?).to_string();
                // The model list reports only limits and methods, not tools or image input.
                Some(ModelInfo {
                    name: m["displayName"].as_str().unwrap_or(&id).to_string(),
                    facts: Facts {
                        context: Tokens::reported(&m["inputTokenLimit"]),
                        ..Default::default()
                    },
                    id,
                })
            })
            .collect()
    }
}

struct Dec {
    calls: usize,
}

impl Decoder for Dec {
    fn event(&mut self, data: &Value, reply: &mut Reply) -> Result<Option<String>, String> {
        if let Some(e) = data.get("error") {
            return Err(e["message"]
                .as_str()
                .unwrap_or("the provider reported an error")
                .into());
        }
        if let Some(reason) = data["promptFeedback"]["blockReason"].as_str() {
            return Err(format!("Gemini blocked the prompt ({reason})."));
        }
        if let Some(m) = data["modelVersion"].as_str() {
            reply.model = Some(m.into());
        }
        let u = &data["usageMetadata"];
        if u.is_object() {
            reply.usage.input = u["promptTokenCount"].as_u64();
            reply.usage.output = u["candidatesTokenCount"].as_u64();
        }
        let cand = &data["candidates"][0];
        let mut shown = String::new();
        for p in cand["content"]["parts"].as_array().into_iter().flatten() {
            if p["thought"] == true {
                continue;
            }
            if let Some(t) = p["text"].as_str() {
                reply.push_text(t);
                shown.push_str(t);
            } else if p.get("functionCall").is_some() {
                self.calls += 1;
                let f = &p["functionCall"];
                reply.parts.push(Part::ToolCall {
                    id: format!("call_{}", self.calls),
                    name: f["name"].as_str().unwrap_or("").into(),
                    input: f["args"].clone(),
                });
            }
        }
        if let Some(r) = cand["finishReason"].as_str() {
            reply.stop = Some(map_stop(r));
            reply.done = true;
        }
        Ok((!shown.is_empty()).then_some(shown))
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{convo, run, sampling};
    use super::*;

    #[test]
    fn urls_and_body() {
        assert_eq!(
            Gemini.chat_url("B", "models/gem-x", true),
            "B/models/gem-x:streamGenerateContent?alt=sse"
        );
        assert_eq!(
            Gemini.chat_url("B", "gem-x", false),
            "B/models/gem-x:generateContent"
        );
        let s = sampling();
        let msgs = convo();
        let req = ChatRequest {
            tools: &[],
            model: "gem-x",
            system: "Sys",
            messages: &msgs,
            sampling: &s,
            stream: true,
        };
        let b = Gemini.body(&Provider::default(), &req);
        assert_eq!(b["systemInstruction"]["parts"][0]["text"], "Sys");
        assert_eq!(b["contents"][1]["role"], "model");
        assert_eq!(
            b["contents"][1]["parts"][1]["functionCall"]["name"],
            "weather"
        );
        assert_eq!(
            b["contents"][2]["parts"][0]["functionResponse"]["response"]["content"],
            "21C"
        );
        assert_eq!(b["contents"][3]["parts"].as_array().unwrap().len(), 1);
        assert_eq!(
            (
                b["generationConfig"]["maxOutputTokens"].as_u64(),
                b["generationConfig"]["topP"].as_f64()
            ),
            (Some(500), Some(0.8))
        );
        assert!(b.get("reasoning_effort").is_none());
    }

    #[test]
    fn decodes_stream_skipping_thoughts() {
        let evs = [
            json!({"candidates": [{"content": {"parts": [{"text": "plan", "thought": true}]}}], "modelVersion": "gem-x-001"}),
            json!({"candidates": [{"content": {"parts": [{"text": "Hel"}]}}]}),
            json!({"candidates": [{"content": {"parts": [{"text": "lo"}]}, "finishReason": "STOP"}], "usageMetadata": {"promptTokenCount": 3, "candidatesTokenCount": 2}}),
        ];
        let (r, shown) = run(&Gemini, &evs);
        assert_eq!(
            (shown.as_str(), r.done, r.stop.as_deref(), r.usage.input),
            ("Hello", true, Some("end"), Some(3))
        );
        let mut d = Gemini.decoder();
        assert!(d
            .event(
                &json!({"promptFeedback": {"blockReason": "SAFETY"}}),
                &mut Reply::default()
            )
            .unwrap_err()
            .contains("SAFETY"));
        let mut f = Reply::default();
        Gemini.decode_full(&json!([{"candidates": [{"content": {"parts": [{"text": "A"}]}}]}, {"candidates": [{"content": {"parts": [{"text": "B"}]}, "finishReason": "MAX_TOKENS"}]}]), &mut f).unwrap();
        assert_eq!(
            (f.text(), f.stop.as_deref()),
            ("AB".into(), Some("max_tokens"))
        );
        assert!(Gemini
            .decode_full(&json!({"choices": []}), &mut Reply::default())
            .is_err());
        let m = Gemini.models(&json!({"models": [{"name": "models/emb", "supportedGenerationMethods": ["embedContent"]}, {"name": "models/gem-x", "displayName": "Gem X", "inputTokenLimit": 1048576, "supportedGenerationMethods": ["generateContent"]}]}));
        assert_eq!(m.len(), 1);
        assert_eq!(
            (
                m[0].id.as_str(),
                m[0].facts.context.as_ref().map(|t| t.value)
            ),
            ("gem-x", Some(1048576))
        );
        assert!(m[0].facts.tools.is_none() && m[0].facts.image_input.is_none());
    }
}
