//! HTTP for every provider: authentication, headers, proxy, TLS, timeouts, retries, streaming,
//! readable errors, the connection test and the optional network log.

use crate::adapters::{self, Adapter, ModelInfo};
use crate::chat::{ChatRequest, Message, Reply, Sampling};
use crate::config::{AuthKind, Provider};
use crate::secrets::{redact, Secret};
use crate::sse;
use futures_util::StreamExt;
use reqwest::{Client, Method, RequestBuilder, Response, Url};
use serde::Serialize;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::oneshot;

/* Network log: method, address without query string, status and timing only. */

#[derive(Serialize, ts_rs::TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogEntry {
    #[ts(type = "number")]
    pub time: u64,
    pub provider: String,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    #[ts(type = "number")]
    pub ms: u64,
    pub error: Option<String>,
}

static LOG_ON: AtomicBool = AtomicBool::new(false);
static LOG: Mutex<VecDeque<LogEntry>> = Mutex::new(VecDeque::new());

pub fn set_logging(on: bool) {
    LOG_ON.store(on, Ordering::Relaxed);
    if !on {
        LOG.lock().unwrap().clear();
    }
}

pub fn log_entries() -> Vec<LogEntry> {
    LOG.lock().unwrap().iter().rev().cloned().collect()
}

pub fn clear_log() {
    LOG.lock().unwrap().clear();
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Scheme, host, port and path only: no credentials, no query string.
/// Every address a provider's credentials can reach: the origins of its base and endpoint URLs,
/// and its proxy. Saved credentials are bound to this value and dropped when it changes.
pub fn destination(p: &Provider) -> String {
    let origin = |u: &str| {
        Url::parse(&u.replace("{model}", "m"))
            .map(|u| u.origin().ascii_serialization())
            .unwrap_or_default()
    };
    let base = if p.base_url.is_empty() {
        adapters::get(p.protocol).default_base()
    } else {
        p.base_url.as_str()
    };
    let endpoint = if p.endpoint.is_empty() {
        String::new()
    } else {
        origin(&p.endpoint)
    };
    let mut d = format!("{} {} {}", origin(base), endpoint, p.proxy.trim())
        .trim()
        .to_string();
    // Turning certificate checks off also needs the key entered again: anyone on the path could read it.
    if !p.verify_tls {
        d.push_str(" insecure");
    }
    d
}

/// The origin (scheme, host, port) of a URL, or "" when it doesn't parse.
fn origin_of(u: &str) -> String {
    Url::parse(u)
        .map(|u| u.origin().ascii_serialization())
        .unwrap_or_default()
}

pub fn public_url(url: &str) -> String {
    match Url::parse(url) {
        Ok(u) => format!(
            "{}://{}{}{}",
            u.scheme(),
            u.host_str().unwrap_or(""),
            u.port().map(|p| format!(":{p}")).unwrap_or_default(),
            u.path()
        ),
        Err(_) => url.split(['?', '#']).next().unwrap_or("").to_string(),
    }
}

fn snippet(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() > max {
        format!("{}…", flat.chars().take(max).collect::<String>())
    } else {
        flat
    }
}

fn join(prefix: &str, key: &str) -> String {
    if prefix.is_empty() {
        key.to_string()
    } else {
        format!("{prefix} {key}")
    }
}

const RETRY_STATUS: [u16; 6] = [429, 500, 502, 503, 504, 529];

#[derive(Serialize, ts_rs::TS, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Step {
    #[ts(type = "\"config\" | \"reach\" | \"auth\" | \"model\" | \"complete\" | \"stream\"")]
    pub id: &'static str,
    #[ts(type = "string")]
    pub label: &'static str,
    /// "ok", "warn", "fail" or "skip".
    #[ts(type = "\"ok\" | \"warn\" | \"fail\" | \"skip\"")]
    pub status: &'static str,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub http: Option<u16>,
}

pub struct Conn<'a> {
    pub p: &'a Provider,
    secret: &'a Secret,
    a: &'static dyn Adapter,
    timeout: u64,
    retries: u32,
}

impl<'a> Conn<'a> {
    pub fn new(p: &'a Provider, secret: &'a Secret, timeout: u64, retries: u32) -> Self {
        Conn {
            p,
            secret,
            a: adapters::get(p.protocol),
            timeout: timeout.max(5),
            retries,
        }
    }

    fn err(&self, msg: &str) -> String {
        format!("{}: {}", self.p.name, redact(msg, &self.secret.values()))
    }

    fn base(&self) -> Result<String, String> {
        let b = if self.p.base_url.is_empty() {
            self.a.default_base()
        } else {
            self.p.base_url.as_str()
        };
        if b.is_empty() {
            Err(self.err("set a base URL first."))
        } else {
            Ok(b.trim_end_matches('/').to_string())
        }
    }

    fn chat_url(&self, model: &str, stream: bool) -> Result<String, String> {
        let (url, bound) = if !self.p.endpoint.is_empty() {
            let url = self
                .p
                .endpoint
                .replace("{model}", model.strip_prefix("models/").unwrap_or(model));
            (url, self.p.endpoint.replace("{model}", "m"))
        } else {
            let base = self.base()?;
            (self.a.chat_url(&base, model, stream), base)
        };
        // The model id is put into the URL. It must never change where the request (and the key) goes.
        if origin_of(&url).is_empty() || origin_of(&url) != origin_of(&bound) {
            return Err(self.err(
                "this model name would change the server address, so the request was not sent.",
            ));
        }
        Ok(url)
    }

    fn client(&self) -> Result<Client, String> {
        let mut b = Client::builder()
            .connect_timeout(Duration::from_secs(self.timeout.min(15)))
            .read_timeout(Duration::from_secs(self.timeout))
            .user_agent(concat!("Lumen/", env!("CARGO_PKG_VERSION")));
        if !self.p.proxy.is_empty() {
            b = b.proxy(
                reqwest::Proxy::all(&self.p.proxy)
                    .map_err(|_| self.err("the proxy URL is not valid."))?,
            );
        }
        if !self.p.verify_tls {
            b = b.danger_accept_invalid_certs(true);
        }
        // reqwest drops only Authorization on a cross-host redirect, not x-api-key, x-goog-api-key or custom
        // key headers. Follow redirects only within the same origin.
        b = b.redirect(reqwest::redirect::Policy::custom(|a| {
            let same = a
                .previous()
                .first()
                .is_some_and(|first| first.origin() == a.url().origin());
            if same && a.previous().len() < 5 {
                a.follow()
            } else {
                a.stop()
            }
        }));
        b.build().map_err(|e| self.err(&e.to_string()))
    }

    fn request(
        &self,
        client: &Client,
        method: Method,
        url: &str,
        model: &str,
    ) -> Result<RequestBuilder, String> {
        let mut url = Url::parse(url)
            .map_err(|_| self.err(&format!("“{}” is not a valid URL.", public_url(url))))?;
        let key = self.secret.key.trim();
        let auth = &self.p.auth;
        let mut query: Vec<(&str, &str)> = self
            .p
            .query
            .iter()
            .map(|q| (q.name.trim(), q.value.as_str()))
            .collect();
        if auth.kind == AuthKind::Query && !key.is_empty() {
            query.push((auth.param.as_str(), key));
        }
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        let mut rb = client.request(method, url);
        if !key.is_empty() {
            let (default_header, default_prefix) = self.a.default_auth();
            rb = match auth.kind {
                AuthKind::Default => rb.header(default_header, join(default_prefix, key)),
                AuthKind::Bearer => rb.header(
                    if auth.header.is_empty() {
                        "Authorization"
                    } else {
                        auth.header.as_str()
                    },
                    join(
                        if auth.prefix.is_empty() {
                            "Bearer"
                        } else {
                            &auth.prefix
                        },
                        key,
                    ),
                ),
                AuthKind::Header => rb.header(auth.header.as_str(), join(&auth.prefix, key)),
                AuthKind::Query | AuthKind::None => rb,
            };
        }
        for (k, v) in self.a.headers(self.p, model) {
            rb = rb.header(k, v);
        }
        for name in &self.p.headers {
            if let Some(v) = self.secret.headers.get(name) {
                rb = rb.header(name.as_str(), v.as_str());
            }
        }
        Ok(rb)
    }

    fn net_err(&self, e: reqwest::Error) -> String {
        let mut chain = String::new();
        let mut src = std::error::Error::source(&e);
        while let Some(s) = src {
            chain = format!("{chain}: {s}");
            src = s.source();
        }
        let why = if e.is_timeout() {
            format!("no response within {} seconds. Check that the server is running, or raise the timeout.", self.timeout)
        } else if e.is_connect() {
            format!("could not connect{chain}. Check the URL, that the server is running, and any proxy or firewall.")
        } else if e.is_builder() {
            "the request could not be built. Check custom header names and values, and the URL."
                .to_string()
        } else {
            format!("{}{chain}", e.without_url())
        };
        self.err(&why)
    }

    fn http_err(&self, status: u16, text: &str) -> String {
        let detail = serde_json::from_str::<Value>(text)
            .ok()
            .and_then(|v| self.a.error_message(&v))
            .unwrap_or_else(|| snippet(text, 200));
        let hint = match status {
            401 => "authentication failed. Check the API key and the authentication method.",
            403 => "access denied. The key may not have access to this model or endpoint.",
            404 => "not found. Check the base URL, endpoint URL and model ID.",
            405 => "method not allowed. Check the HTTP method and endpoint URL.",
            408 | 504 => "the server timed out.",
            413 => "the request is too large. Try a shorter conversation or a lower history limit.",
            400 | 422 => "the request was rejected.",
            429 => "rate limited or out of credit. Wait and try again, or check your plan.",
            500..=599 => "the provider had a server error. Try again later.",
            _ => "unexpected response.",
        };
        let detail = snippet(&detail, 300);
        self.err(&if detail.is_empty() {
            format!("{hint} (HTTP {status})")
        } else {
            format!("{hint} (HTTP {status}) — {detail}")
        })
    }

    fn format_err(&self, text: &str) -> String {
        let start = snippet(text, 120);
        self.err(&format!(
            "the response is not in {} format. Check the protocol setting.{}",
            self.a.protocol().label(),
            if start.is_empty() {
                " The response was empty.".to_string()
            } else {
                format!(" It began: “{start}”")
            }
        ))
    }

    fn log(
        &self,
        method: &Method,
        url: &str,
        start: Instant,
        status: Option<u16>,
        error: Option<String>,
    ) {
        if !LOG_ON.load(Ordering::Relaxed) {
            return;
        }
        let mut log = LOG.lock().unwrap();
        log.push_back(LogEntry {
            time: now_ms(),
            provider: self.p.name.clone(),
            method: method.to_string(),
            url: public_url(url),
            status,
            ms: start.elapsed().as_millis() as u64,
            error,
        });
        while log.len() > 200 {
            log.pop_front();
        }
    }

    /// Sends with retries on connection failures, timeouts, 429 and 5xx. Ok(None) means stopped.
    async fn send(
        &self,
        method: Method,
        rb: RequestBuilder,
        url: &str,
        stop: &mut oneshot::Receiver<()>,
    ) -> Result<Option<Response>, String> {
        let mut attempt = 0;
        loop {
            let start = Instant::now();
            let Some(this) = rb.try_clone() else {
                return Err(self.err("the request could not be repeated."));
            };
            let r = tokio::select! {
                _ = &mut *stop => return Ok(None),
                r = this.send() => r,
            };
            let wait = match r {
                Ok(res) => {
                    let status = res.status().as_u16();
                    self.log(&method, url, start, Some(status), None);
                    if attempt >= self.retries || !RETRY_STATUS.contains(&status) {
                        return Ok(Some(res));
                    }
                    let after = res
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse::<u64>().ok());
                    after
                        .map(|s| Duration::from_secs(s.min(20)))
                        .unwrap_or(Duration::from_millis(800 << attempt))
                }
                Err(e) => {
                    self.log(
                        &method,
                        url,
                        start,
                        None,
                        Some(if e.is_timeout() {
                            "timeout".into()
                        } else {
                            "connection failed".into()
                        }),
                    );
                    if attempt >= self.retries || !(e.is_connect() || e.is_timeout()) {
                        return Err(self.net_err(e));
                    }
                    Duration::from_millis(800 << attempt)
                }
            };
            attempt += 1;
            tokio::select! {
                _ = &mut *stop => return Ok(None),
                _ = tokio::time::sleep(wait) => {}
            }
        }
    }

    pub async fn models(&self) -> Result<Vec<ModelInfo>, String> {
        let url = self.a.models_url(&self.base()?);
        let client = self.client()?;
        let (_keep, mut never) = oneshot::channel::<()>();
        let rb = self.request(&client, Method::GET, &url, "")?;
        let Some(res) = self.send(Method::GET, rb, &url, &mut never).await? else {
            return Ok(vec![]);
        };
        let status = res.status().as_u16();
        let text = res.text().await.map_err(|e| self.net_err(e))?;
        if !(200..300).contains(&status) {
            return Err(self.http_err(status, &text));
        }
        let body: Value = serde_json::from_str(&text).map_err(|_| self.format_err(&text))?;
        Ok(adapters::dedupe(self.a.models(&body)))
    }

    /// Sends one chat request. Streamed text goes to `on_text`; Ok(None) means the user stopped it.
    pub async fn chat(
        &self,
        req: &ChatRequest<'_>,
        on_text: &(dyn Fn(&str) + Send + Sync),
        stop: &mut oneshot::Receiver<()>,
    ) -> Result<Option<Reply>, String> {
        let method = if self.p.method == "PUT" {
            Method::PUT
        } else {
            Method::POST
        };
        let url = self.chat_url(req.model, req.stream)?;
        let client = self.client()?;
        let body = self.a.body(self.p, req).to_string();
        let rb = self
            .request(&client, method.clone(), &url, req.model)?
            .header("content-type", "application/json")
            .body(body);
        let Some(res) = self.send(method, rb, &url, stop).await? else {
            return Ok(None);
        };
        let status = res.status().as_u16();
        if !(200..300).contains(&status) {
            let text = res.text().await.unwrap_or_default();
            return Err(self.http_err(status, &text));
        }
        let is_sse = res
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|c| c.contains("event-stream"));
        let mut reply = Reply::default();
        if !is_sse {
            let text = tokio::select! {
                _ = &mut *stop => return Ok(None),
                t = res.text() => t.map_err(|e| self.net_err(e))?,
            };
            let body: Value = serde_json::from_str(&text).map_err(|_| self.format_err(&text))?;
            if body.get("error").is_some_and(|e| !e.is_null()) {
                return Err(self.err(
                    &self
                        .a
                        .error_message(&body)
                        .unwrap_or_else(|| snippet(&text, 300)),
                ));
            }
            self.a
                .decode_full(&body, &mut reply)
                .map_err(|_| self.format_err(&text))?;
            let t = reply.text();
            if !t.is_empty() {
                on_text(&t);
            }
            return Ok(Some(reply));
        }
        reply.streamed = true;
        let mut stream = res.bytes_stream();
        let mut parser = sse::Parser::default();
        let mut decoder = self.a.decoder();
        let mut first_bytes = String::new();
        loop {
            let chunk = tokio::select! {
                _ = &mut *stop => return Ok(None),
                c = stream.next() => c,
            };
            let ended = chunk.is_none();
            let events = match chunk {
                Some(c) => {
                    let c = c.map_err(|e| self.net_err(e))?;
                    if first_bytes.len() < 200 {
                        first_bytes.push_str(&String::from_utf8_lossy(&c));
                    }
                    parser.push(&c)
                }
                None => parser.finish(),
            };
            for data in events {
                if data.trim() == "[DONE]" {
                    reply.done = true;
                    continue;
                }
                let Ok(v) = serde_json::from_str::<Value>(&data) else {
                    continue;
                };
                if let Some(t) = decoder.event(&v, &mut reply).map_err(|e| self.err(&e))? {
                    on_text(&t);
                }
            }
            if ended {
                break;
            }
        }
        decoder.finish(&mut reply);
        if !reply.done {
            return Err(if reply.parts.is_empty() {
                self.format_err(&first_bytes)
            } else {
                self.err("the reply stream ended early. Try again.")
            });
        }
        Ok(Some(reply))
    }

    /// The connection test: configuration, reachability, authentication, model, completion, streaming.
    pub async fn test(&self, model: &str) -> Vec<Step> {
        let mut steps = vec![];
        let step = |id, label, status, detail: String, ms: Option<u64>, http: Option<u16>| Step {
            id,
            label,
            status,
            detail,
            ms,
            http,
        };

        let needs_key = self.p.auth.kind != AuthKind::None;
        let config = match self.chat_url(if model.is_empty() { "model" } else { model }, true) {
            Err(e) => step("config", "Configuration", "fail", e, None, None),
            Ok(_) if needs_key && self.secret.key.trim().is_empty() => step("config", "Configuration", "warn", "No API key is saved. That is fine for local servers; set Authentication to None to silence this.".into(), None, None),
            Ok(url) if !self.secret.is_empty() && Url::parse(&url).is_ok_and(|u| u.scheme() == "http" && !matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))) => {
                step("config", "Configuration", "warn", format!("{} is plain http, so the key travels unencrypted. Use https unless this server is on a network you trust.", public_url(&url)), None, None)
            }
            Ok(url) => step("config", "Configuration", "ok", format!("{} at {}", self.a.protocol().label(), public_url(&url)), None, None),
        };
        let failed = config.status == "fail";
        steps.push(config);
        if failed {
            return steps;
        }

        let mut listed: Option<Vec<ModelInfo>> = None;
        match self.base() {
            Err(_) => {
                steps.push(step(
                    "reach",
                    "Endpoint reachable",
                    "skip",
                    "No base URL, so reachability is checked by the test completion.".into(),
                    None,
                    None,
                ));
                steps.push(step(
                    "auth",
                    "Authentication",
                    "skip",
                    "Checked by the test completion.".into(),
                    None,
                    None,
                ));
            }
            Ok(base) => {
                let url = self.a.models_url(&base);
                let start = Instant::now();
                let attempt = async {
                    let client = self.client()?;
                    let res = self
                        .request(&client, Method::GET, &url, "")?
                        .send()
                        .await
                        .map_err(|e| self.net_err(e))?;
                    let status = res.status().as_u16();
                    Ok::<_, String>((status, res.text().await.unwrap_or_default()))
                };
                let (status, text) = match attempt.await {
                    Ok(r) => r,
                    Err(e) => {
                        steps.push(step(
                            "reach",
                            "Endpoint reachable",
                            "fail",
                            e,
                            Some(start.elapsed().as_millis() as u64),
                            None,
                        ));
                        return steps;
                    }
                };
                let ms = start.elapsed().as_millis() as u64;
                steps.push(step(
                    "reach",
                    "Endpoint reachable",
                    "ok",
                    format!("{} answered", public_url(&url)),
                    Some(ms),
                    Some(status),
                ));
                match status {
                    200..=299 => {
                        let list = serde_json::from_str::<Value>(&text).ok().map(|v| self.a.models(&v)).unwrap_or_default();
                        steps.push(step("auth", "Authentication", "ok", format!("Accepted. The provider lists {} models.", list.len()), Some(ms), Some(status)));
                        listed = Some(list);
                    }
                    401 | 403 => {
                        steps.push(step("auth", "Authentication", "fail", self.http_err(status, &text), Some(ms), Some(status)));
                        return steps;
                    }
                    404 | 405 => steps.push(step("auth", "Authentication", "skip", "This server has no model list, so the key is checked by the test completion.".into(), None, Some(status))),
                    _ => steps.push(step("auth", "Authentication", "warn", self.http_err(status, &text), Some(ms), Some(status))),
                }
            }
        }

        if model.is_empty() {
            steps.push(step(
                "model",
                "Model available",
                "fail",
                "Choose or add a model to test.".into(),
                None,
                None,
            ));
            return steps;
        }
        steps.push(match &listed {
            Some(l) if !l.is_empty() && l.iter().any(|m| m.id == model || format!("models/{}", m.id) == model) => step("model", "Model available", "ok", format!("{model} is listed by the provider."), None, None),
            Some(l) if !l.is_empty() => step("model", "Model available", "warn", format!("{model} is not in the provider's list. It may still work if the service accepts aliases."), None, None),
            _ => step("model", "Model available", "skip", "The provider's model list is not available, so the test completion checks the model.".into(), None, None),
        });

        let msgs = [Message::user("Reply with just the word OK.")];
        let sampling = Sampling {
            max_tokens: Some(1024),
            ..Default::default()
        };
        let (_keep, mut never) = oneshot::channel::<()>();
        for stream in [false, true] {
            let req = ChatRequest {
                tools: &[],
                model,
                system: "",
                messages: &msgs,
                sampling: &sampling,
                stream,
            };
            let chunks = std::sync::atomic::AtomicUsize::new(0);
            let first = Mutex::new(None::<u64>);
            let start = Instant::now();
            let on_text = |_: &str| {
                chunks.fetch_add(1, Ordering::Relaxed);
                first
                    .lock()
                    .unwrap()
                    .get_or_insert(start.elapsed().as_millis() as u64);
            };
            let result = self.chat(&req, &on_text, &mut never).await;
            let ms = Some(start.elapsed().as_millis() as u64);
            let (id, label) = if stream {
                ("stream", "Streaming")
            } else {
                ("complete", "Test completion")
            };
            match result {
                Err(e) => {
                    steps.push(step(id, label, "fail", e, ms, None));
                    if !stream {
                        return steps;
                    }
                }
                Ok(None) => {}
                Ok(Some(r)) if !stream => {
                    let text = snippet(&r.text(), 60);
                    steps.push(if text.is_empty() {
                        step(id, label, "warn", format!("Answered with no text (stopped: {}). Thinking models may need a higher output limit.", r.stop.unwrap_or_default()), ms, Some(200))
                    } else {
                        step(id, label, "ok", format!("Replied “{text}”"), ms, Some(200))
                    });
                }
                Ok(Some(r)) => steps.push(if r.streamed {
                    step(
                        id,
                        label,
                        "ok",
                        format!(
                            "{} chunks, first text after {} ms.",
                            chunks.load(Ordering::Relaxed),
                            first.lock().unwrap().unwrap_or(0)
                        ),
                        ms,
                        Some(200),
                    )
                } else {
                    step(
                        id,
                        label,
                        "warn",
                        "The server answered without streaming; replies will appear all at once."
                            .into(),
                        ms,
                        Some(200),
                    )
                }),
            }
        }
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::Protocol;
    use crate::config::{Auth, Pair};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// A one-shot-per-connection HTTP server that records each raw request and answers from `reply`.
    async fn server(
        reply: impl Fn(&str) -> (u16, &'static str, String) + Send + Sync + 'static,
    ) -> (String, std::sync::Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = format!("http://{}", listener.local_addr().unwrap());
        let seen = std::sync::Arc::new(Mutex::new(vec![]));
        let log = seen.clone();
        let reply = std::sync::Arc::new(reply);
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let (log, reply) = (log.clone(), reply.clone());
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 65536];
                    let mut got = 0;
                    loop {
                        let n = sock.read(&mut buf[got..]).await.unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        got += n;
                        let s = String::from_utf8_lossy(&buf[..got]).to_string();
                        if let Some(h) = s.find("\r\n\r\n") {
                            let len = s
                                .lines()
                                .find_map(|l| {
                                    l.to_ascii_lowercase()
                                        .strip_prefix("content-length:")
                                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                                })
                                .unwrap_or(0);
                            if got >= h + 4 + len {
                                break;
                            }
                        }
                    }
                    let req = String::from_utf8_lossy(&buf[..got]).to_string();
                    log.lock().unwrap().push(req.clone());
                    let (status, ctype, body) = reply(&req);
                    if status == 0 {
                        tokio::time::sleep(Duration::from_secs(30)).await;
                        return;
                    }
                    let resp = format!("HTTP/1.1 {status} X\r\ncontent-type: {ctype}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
                    let _ = sock.write_all(resp.as_bytes()).await;
                });
            }
        });
        (addr, seen)
    }

    fn provider(base: &str, protocol: Protocol) -> Provider {
        Provider {
            id: "t".into(),
            name: "Test".into(),
            protocol,
            base_url: base.into(),
            ..Default::default()
        }
    }

    async fn chat(p: &Provider, s: &Secret, stream: bool) -> Result<Option<Reply>, String> {
        let msgs = [Message::user("hi")];
        let sampling = Sampling::default();
        let req = ChatRequest {
            tools: &[],
            model: "m1",
            system: "",
            messages: &msgs,
            sampling: &sampling,
            stream,
        };
        let (_k, mut rx) = oneshot::channel();
        Conn::new(p, s, 5, 0).chat(&req, &|_| {}, &mut rx).await
    }

    const OPENAI_SSE: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\ndata: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";

    #[tokio::test]
    async fn custom_header_auth_query_and_headers_are_sent() {
        let (base, seen) = server(|_| (200, "text/event-stream", OPENAI_SSE.into())).await;
        let mut p = provider(&base, Protocol::Openai);
        p.auth = Auth {
            kind: AuthKind::Header,
            header: "X-Api-Token".into(),
            prefix: "Token".into(),
            param: String::new(),
        };
        p.headers = vec!["X-Org".into()];
        p.query = vec![Pair {
            name: "api-version".into(),
            value: "2".into(),
        }];
        let s = Secret {
            key: "sk-abc123".into(),
            headers: [("X-Org".to_string(), "org-9".to_string())].into(),
            ..Default::default()
        };
        let r = chat(&p, &s, true).await.unwrap().unwrap();
        assert_eq!(r.text(), "Hi");
        assert!(r.streamed);
        let req = seen.lock().unwrap()[0].to_ascii_lowercase();
        assert!(req.starts_with("post /chat/completions?api-version=2 "));
        assert!(req.contains("x-api-token: token sk-abc123"));
        assert!(req.contains("x-org: org-9"));
        assert!(!req.contains("authorization:"));
    }

    #[tokio::test]
    async fn protocol_default_auth_bearer_query_and_none() {
        let (base, seen) = server(|_| {
            (
                200,
                "application/json",
                r#"{"choices":[{"message":{"content":"OK"},"finish_reason":"stop"}]}"#.into(),
            )
        })
        .await;
        let s = Secret {
            key: "k-12345".into(),
            ..Default::default()
        };
        let mut p = provider(&base, Protocol::Openai);
        chat(&p, &s, false).await.unwrap();
        p.auth.kind = AuthKind::Query;
        p.auth.param = "key".into();
        chat(&p, &s, false).await.unwrap();
        p.auth.kind = AuthKind::None;
        chat(&p, &s, false).await.unwrap();
        let reqs = seen.lock().unwrap().clone();
        assert!(reqs[0]
            .to_ascii_lowercase()
            .contains("authorization: bearer k-12345"));
        assert!(reqs[1].starts_with("POST /chat/completions?key=k-12345 "));
        assert!(!reqs[2].contains("k-12345"));
    }

    #[tokio::test]
    async fn invalid_key_gives_clear_redacted_error() {
        let (base, _) = server(|_| {
            (
                401,
                "application/json",
                r#"{"error":{"message":"Incorrect API key provided: sk-wrong-999."}}"#.into(),
            )
        })
        .await;
        let s = Secret {
            key: "sk-wrong-999".into(),
            ..Default::default()
        };
        let e = chat(&provider(&base, Protocol::Openai), &s, true)
            .await
            .unwrap_err();
        assert!(e.starts_with("Test: authentication failed"), "{e}");
        assert!(e.contains("HTTP 401"));
        assert!(!e.contains("sk-wrong-999"), "{e}");
    }

    #[tokio::test]
    async fn timeout_is_reported() {
        let (base, _) = server(|_| (0, "", String::new())).await;
        let p = provider(&base, Protocol::Openai);
        let msgs = [Message::user("hi")];
        let sampling = Sampling::default();
        let req = ChatRequest {
            tools: &[],
            model: "m",
            system: "",
            messages: &msgs,
            sampling: &sampling,
            stream: false,
        };
        let (_k, mut rx) = oneshot::channel();
        let e = Conn::new(&p, &Secret::default(), 5, 0)
            .chat(&req, &|_| {}, &mut rx)
            .await
            .unwrap_err();
        assert!(e.contains("no response within 5 seconds"), "{e}");
    }

    #[tokio::test]
    async fn wrong_protocol_is_explained() {
        // An Anthropic stream read with the OpenAI adapter, and an HTML page.
        let (base, _) = server(|req| {
            if req.contains("stream\":true") {
                (
                    200,
                    "text/event-stream",
                    "event: message_start\ndata: {\"type\":\"message_start\"}\n\n".into(),
                )
            } else {
                (200, "text/html", "<html>login</html>".into())
            }
        })
        .await;
        let p = provider(&base, Protocol::Openai);
        let e = chat(&p, &Secret::default(), true).await.unwrap_err();
        assert!(e.contains("not in OpenAI Chat Completions format"), "{e}");
        let e = chat(&p, &Secret::default(), false).await.unwrap_err();
        assert!(e.contains("It began: “<html>login</html>”"), "{e}");
    }

    #[tokio::test]
    async fn retries_on_server_error_then_succeeds() {
        let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let c = count.clone();
        let (base, _) = server(move |_| {
            if c.fetch_add(1, Ordering::SeqCst) == 0 {
                (503, "text/plain", "busy".into())
            } else {
                (200, "text/event-stream", OPENAI_SSE.into())
            }
        })
        .await;
        let p = provider(&base, Protocol::Openai);
        let msgs = [Message::user("hi")];
        let sampling = Sampling::default();
        let req = ChatRequest {
            tools: &[],
            model: "m",
            system: "",
            messages: &msgs,
            sampling: &sampling,
            stream: true,
        };
        let (_k, mut rx) = oneshot::channel();
        let r = Conn::new(&p, &Secret::default(), 5, 1)
            .chat(&req, &|_| {}, &mut rx)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(r.text(), "Hi");
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn model_discovery_and_connection_test() {
        let (base, _) = server(|req| {
            if req.starts_with("GET /models") {
                (
                    200,
                    "application/json",
                    r#"{"data":[{"id":"m1"},{"id":"m2"},{"id":"m1","context_length":5}]}"#.into(),
                )
            } else if req.contains("\"stream\":true") {
                (200, "text/event-stream", OPENAI_SSE.into())
            } else {
                (
                    200,
                    "application/json",
                    r#"{"choices":[{"message":{"content":"OK"},"finish_reason":"stop"}]}"#.into(),
                )
            }
        })
        .await;
        let mut p = provider(&base, Protocol::Openai);
        p.auth.kind = AuthKind::None;
        let s = Secret::default();
        let models = Conn::new(&p, &s, 5, 0).models().await.unwrap();
        assert_eq!(
            models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["m1", "m2"],
            "a repeated id is listed once"
        );
        let steps = Conn::new(&p, &s, 5, 0).test("m1").await;
        let statuses: Vec<_> = steps.iter().map(|s| (s.id, s.status)).collect();
        assert_eq!(
            statuses,
            [
                ("config", "ok"),
                ("reach", "ok"),
                ("auth", "ok"),
                ("model", "ok"),
                ("complete", "ok"),
                ("stream", "ok")
            ]
        );
        let steps = Conn::new(&p, &s, 5, 0).test("custom-model").await;
        assert_eq!(steps[3].status, "warn");
    }

    /// Two accounts of each new preset on their own mock paths: every request goes to the chosen
    /// account's address with its own key and the exact model id, streamed in that service's format.
    #[tokio::test]
    async fn new_presets_route_each_account_to_its_own_server_and_key() {
        const RESP_SSE: &str = "data: {\"type\":\"response.output_text.delta\",\"delta\":\"Hi\"}

data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\"}}

";
        let (base, seen) = server(|req| {
            if req.contains(" /xai") {
                (200, "text/event-stream", RESP_SSE.into())
            } else {
                (200, "text/event-stream", OPENAI_SSE.into())
            }
        })
        .await;
        for (preset, path) in [
            ("mistral", "chat/completions"),
            ("xai", "responses"),
            ("cerebras", "chat/completions"),
        ] {
            for acct in ["a", "b"] {
                let mut p = crate::presets::preset(preset).unwrap();
                p.id = format!("{preset}-{acct}");
                p.base_url = format!("{base}/{preset}{acct}");
                let key = format!("key-{preset}-{acct}");
                let s = Secret {
                    key: key.clone(),
                    ..Default::default()
                };
                let msgs = [Message::user("hi")];
                let sampling = Sampling::default();
                let model = format!("{preset}/model-{acct}");
                let req = ChatRequest {
                    tools: &[],
                    model: &model,
                    system: "",
                    messages: &msgs,
                    sampling: &sampling,
                    stream: true,
                };
                let (_k, mut rx) = oneshot::channel();
                let r = Conn::new(&p, &s, 5, 0)
                    .chat(&req, &|_| {}, &mut rx)
                    .await
                    .unwrap()
                    .unwrap();
                assert_eq!(r.text(), "Hi", "{preset} {acct} streams");
                let last = seen.lock().unwrap().last().unwrap().clone();
                assert!(
                    last.starts_with(&format!("POST /{preset}{acct}/{path} ")),
                    "{last}"
                );
                assert!(last
                    .to_ascii_lowercase()
                    .contains(&format!("authorization: bearer {key}")));
                assert!(last.contains(&format!("\"model\":\"{model}\"")));
            }
        }
        // No key ever reached another account's address.
        for req in seen.lock().unwrap().iter() {
            let path = req.split(' ').nth(1).unwrap();
            let owner = path.split('/').nth(1).unwrap();
            let (preset, acct) = owner.split_at(owner.len() - 1);
            assert!(req.contains(&format!("key-{preset}-{acct}")));
            assert_eq!(req.matches("key-").count(), 1, "{req}");
        }
    }

    #[test]
    fn destination_covers_base_endpoint_and_proxy() {
        let mut p = Provider {
            protocol: Protocol::Anthropic,
            ..Default::default()
        };
        assert_eq!(destination(&p), "https://api.anthropic.com");
        p.base_url = "https://gw.example:8443/v1".into();
        let before = destination(&p);
        p.base_url = "https://gw.example:8443/v2".into();
        assert_eq!(
            destination(&p),
            before,
            "a path change keeps the same server"
        );
        p.endpoint = "https://other.example/{model}/chat".into();
        assert_ne!(destination(&p), before);
        p.proxy = "http://127.0.0.1:8080".into();
        assert!(destination(&p).ends_with("http://127.0.0.1:8080"));
        let checked = destination(&p);
        p.verify_tls = false;
        assert_ne!(
            destination(&p),
            checked,
            "turning TLS checks off rebinds the key"
        );
    }

    #[tokio::test]
    async fn a_model_name_cannot_change_the_server() {
        // Saved settings could put {model} in the host (a restored file, or one edited by hand).
        let mut p = provider("", Protocol::Openai);
        p.endpoint = "https://api.example.co{model}/chat".into();
        let s = Secret {
            key: "SECRET".into(),
            ..Default::default()
        };
        let e = chat(&p, &s, false).await.unwrap_err();
        assert!(e.contains("would change the server address"), "{e}");
        assert!(!e.contains("SECRET"));
    }

    #[test]
    fn public_url_strips_query_and_credentials() {
        assert_eq!(
            public_url("https://u:p@x.example:8443/v1/models?key=SECRET"),
            "https://x.example:8443/v1/models"
        );
    }
}
