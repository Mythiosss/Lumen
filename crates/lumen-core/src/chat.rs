//! Lumen's provider-neutral conversation model. Protocol adapters convert it to and from each
//! API's wire format, so the conversation engine never sees provider formats.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Serialize, Deserialize, ts_rs::TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    /// OpenAI Chat Completions and the many services that copy it.
    Openai,
    /// OpenAI Responses API.
    Responses,
    Anthropic,
    Gemini,
}

impl Protocol {
    pub fn label(self) -> &'static str {
        match self {
            Protocol::Openai => "OpenAI Chat Completions",
            Protocol::Responses => "OpenAI Responses",
            Protocol::Anthropic => "Anthropic Messages",
            Protocol::Gemini => "Google Gemini",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    User,
    Assistant,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Part {
    Text {
        text: String,
    },
    ToolCall {
        id: String,
        name: String,
        input: Value,
    },
    ToolResult {
        id: String,
        name: String,
        content: String,
        #[serde(default)]
        is_error: bool,
    },
    /// A provider-specific block (such as signed thinking) that is only sent back to the protocol that made it.
    Native {
        protocol: Protocol,
        value: Value,
    },
    /// An image for the model, base64. Only in prepared requests: saved messages refer to files instead.
    Image {
        media_type: String,
        data: String,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Usage {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Message {
    pub role: Role,
    pub parts: Vec<Part>,
    /// Model id that wrote an assistant message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Provider configuration id that served an assistant message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// Files attached to a user message (stored copies, see files.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<crate::files::FileRef>,
    /// Workspace excerpts an assistant reply was given, so the user can see what it was based on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<crate::workspace::SourceRef>,
    /// Memory notes an assistant reply was given (experimental Memory).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub memories: Vec<crate::memory::MemoryRef>,
    /// Sub-agents an assistant reply delegated to (experimental Sub-agents).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<crate::agents::AgentRun>,
}

impl Message {
    pub fn user(text: &str) -> Self {
        Message {
            role: Role::User,
            parts: vec![Part::Text { text: text.into() }],
            ..Default::default()
        }
    }

    pub fn text(&self) -> String {
        self.parts
            .iter()
            .filter_map(|p| {
                if let Part::Text { text } = p {
                    Some(text.as_str())
                } else {
                    None
                }
            })
            .collect()
    }
}

/// Sampling and output settings after every override has been applied. `None` means "not sent".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sampling {
    pub temperature: Option<f64>,
    pub top_p: Option<f64>,
    pub max_tokens: Option<u64>,
    pub frequency_penalty: Option<f64>,
    pub presence_penalty: Option<f64>,
    pub reasoning_effort: Option<String>,
    /// Extra top-level request fields, merged into the body last.
    pub extra: Map<String, Value>,
}

/// A tool the model may call. Lumen offers one only for experimental Sub-agents (see agents.rs).
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: String,
    pub description: String,
    /// JSON Schema for the tool's input.
    pub schema: Value,
}

pub struct ChatRequest<'a> {
    /// Usually empty: Lumen runs no tools unless an experimental feature offers one.
    pub tools: &'a [Tool],
    pub model: &'a str,
    pub system: &'a str,
    pub messages: &'a [Message],
    pub sampling: &'a Sampling,
    pub stream: bool,
}

/// A reply as it is decoded from the wire.
#[derive(Default, Debug)]
pub struct Reply {
    pub parts: Vec<Part>,
    pub model: Option<String>,
    /// Normalized: "end", "max_tokens", "tool_use", "refusal", or the provider's own word.
    pub stop: Option<String>,
    pub usage: Usage,
    pub done: bool,
    /// True when the server answered as an event stream.
    pub streamed: bool,
}

impl Reply {
    pub fn push_text(&mut self, s: &str) {
        if let Some(Part::Text { text }) = self.parts.last_mut() {
            text.push_str(s)
        } else {
            self.parts.push(Part::Text { text: s.into() })
        }
    }

    pub fn text(&self) -> String {
        self.parts
            .iter()
            .filter_map(|p| {
                if let Part::Text { text } = p {
                    Some(text.as_str())
                } else {
                    None
                }
            })
            .collect()
    }
}
