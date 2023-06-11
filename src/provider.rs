//! One request to the summary provider: its answer, its usage and its time.
//!
//! OpenAI and Anthropic count tokens and time in their own shapes; harness
//! keeps one shape for both, next to the provider's raw object. The mapping
//! and the date it was checked live in `docs/specs/20261129-provider-usage.md`.

use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Map, Value, json};

use crate::config::Summary;
use crate::keys;

/// What one successful request returned.
#[derive(Debug, Clone)]
pub struct Reply {
    /// The text of the answer: the JSON of the sections.
    pub text: Option<String>,
    /// Why the answer cannot be used, though the request succeeded.
    pub refusal: Option<String>,
    /// `usage` in harness's shape, with the provider's object as `raw`.
    pub usage: Value,
    /// The provider's own processing time, from a response header.
    pub server_ms: Option<u64>,
}

/// An error worth another attempt: the network, a rate limit, a server fault.
#[derive(Debug)]
pub struct Transient(pub String);

impl std::fmt::Display for Transient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Transient {}

struct Raw {
    body: Value,
    server_ms: Option<u64>,
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(timeout))
        .build()
        .into()
}

fn post(
    url: &str,
    headers: &[(&str, String)],
    body: &Value,
    timeout: Duration,
    timing: fn(&str, &str) -> Option<u64>,
) -> Result<Raw> {
    let mut req = agent(timeout).post(url).content_type("application/json");
    for (k, v) in headers {
        req = req.header(*k, v);
    }
    let mut resp = match req.send(body.to_string()) {
        Ok(r) => r,
        Err(e) => return Err(Transient(format!("request to {url}: {e}")).into()),
    };
    let status = resp.status().as_u16();
    let server_ms = resp
        .headers()
        .iter()
        .find_map(|(k, v)| timing(k.as_str(), v.to_str().unwrap_or("")));
    let text = match resp.body_mut().read_to_string() {
        Ok(t) => t,
        Err(e) => return Err(Transient(format!("{url}: reading the response: {e}")).into()),
    };
    if status == 429 || status >= 500 {
        return Err(Transient(format!("{url}: HTTP {status}: {}", short(&text))).into());
    }
    if status >= 400 {
        bail!("{url}: HTTP {status}: {}", short(&text));
    }
    let body = serde_json::from_str(&text).with_context(|| format!("{url}: not JSON"))?;
    Ok(Raw { body, server_ms })
}

pub fn short(s: &str) -> String {
    s.chars().take(300).collect()
}

/// `openai-processing-ms: 1843`.
fn openai_timing(name: &str, value: &str) -> Option<u64> {
    (name.eq_ignore_ascii_case("openai-processing-ms"))
        .then(|| value.trim().parse::<f64>().ok())
        .flatten()
        .map(|ms| ms.round() as u64)
}

/// `server-timing: x-originResponse;dur=1688`, possibly among other metrics.
fn anthropic_timing(name: &str, value: &str) -> Option<u64> {
    if !name.eq_ignore_ascii_case("server-timing") {
        return None;
    }
    value.split(',').find_map(|metric| {
        let mut parts = metric.split(';').map(str::trim);
        if !parts.next()?.eq_ignore_ascii_case("x-originResponse") {
            return None;
        }
        parts
            .find_map(|p| p.strip_prefix("dur="))
            .and_then(|d| d.parse::<f64>().ok())
            .map(|ms| ms.round() as u64)
    })
}

fn num(v: &Value) -> Option<u64> {
    v.as_u64()
}

fn put(out: &mut Map<String, Value>, key: &str, value: Option<u64>) {
    if let Some(n) = value {
        out.insert(key.into(), json!(n));
    }
}

/// OpenAI Responses `usage`: `input_tokens` already includes the cached and
/// the cache-written tokens, `output_tokens` includes reasoning.
pub fn openai_usage(raw: &Value) -> Value {
    if !raw.is_object() {
        return Value::Null;
    }
    let mut out = Map::new();
    put(&mut out, "input", num(&raw["input_tokens"]));
    put(&mut out, "cached", num(&raw["input_tokens_details"]["cached_tokens"]));
    put(
        &mut out,
        "cache_write",
        num(&raw["input_tokens_details"]["cache_write_tokens"]),
    );
    put(&mut out, "output", num(&raw["output_tokens"]));
    put(
        &mut out,
        "reasoning",
        num(&raw["output_tokens_details"]["reasoning_tokens"]),
    );
    out.insert("raw".into(), raw.clone());
    Value::Object(out)
}

/// Anthropic Messages `usage`: `input_tokens` excludes the cache reads and
/// writes, so the total input is their sum; `output_tokens` includes thinking.
pub fn anthropic_usage(raw: &Value) -> Value {
    if !raw.is_object() {
        return Value::Null;
    }
    let mut out = Map::new();
    let write = num(&raw["cache_creation_input_tokens"]);
    let read = num(&raw["cache_read_input_tokens"]);
    let input = num(&raw["input_tokens"]).map(|i| i + write.unwrap_or(0) + read.unwrap_or(0));
    put(&mut out, "input", input);
    put(&mut out, "cached", read);
    put(&mut out, "cache_write", write);
    put(&mut out, "output", num(&raw["output_tokens"]));
    put(
        &mut out,
        "reasoning",
        num(&raw["output_tokens_details"]["thinking_tokens"]),
    );
    out.insert("raw".into(), raw.clone());
    Value::Object(out)
}

/// One request to the OpenAI Responses API.
pub fn openai(cfg: &Summary, prompt: &str, text: &str, schema: &Value, timeout: Duration) -> Result<Reply> {
    let key = keys::get("openai")?;
    let base = std::env::var("HARNESS_OPENAI_BASE_URL").unwrap_or_else(|_| "https://api.openai.com/v1".into());
    let body = json!({
        "model": cfg.model(),
        "store": false,
        "reasoning": {"effort": cfg.effort},
        "instructions": prompt,
        "input": text,
        "text": {"format": {"type": "json_schema", "name": "session_summary", "strict": true, "schema": schema}},
    });
    let r = post(
        &format!("{base}/responses"),
        &[("Authorization", format!("Bearer {key}"))],
        &body,
        timeout,
        openai_timing,
    )?;
    let v = &r.body;
    let usage = openai_usage(&v["usage"]);
    let mut reply = Reply {
        text: None,
        refusal: None,
        usage,
        server_ms: r.server_ms,
    };
    if v["status"].as_str().is_some_and(|s| s != "completed") {
        reply.refusal = Some(format!(
            "OpenAI response is {}: {}",
            v["status"], v["incomplete_details"]
        ));
        return Ok(reply);
    }
    let contents: Vec<Value> = v["output"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| o["type"] == "message")
        .flat_map(|o| o["content"].as_array().cloned().unwrap_or_default())
        .collect();
    reply.text = contents.iter().find_map(|c| {
        (c["type"] == "output_text")
            .then(|| c["text"].as_str().map(String::from))
            .flatten()
    });
    if reply.text.is_none() {
        let refusal = contents.iter().find_map(|c| c["refusal"].as_str().map(String::from));
        reply.refusal = Some(match refusal {
            Some(r) => format!("OpenAI refused: {}", short(&r)),
            None => "OpenAI response has no text".into(),
        });
    }
    Ok(reply)
}

/// One request to the Anthropic Messages API.
pub fn anthropic(cfg: &Summary, prompt: &str, text: &str, schema: &Value, timeout: Duration) -> Result<Reply> {
    let key = keys::get("anthropic")?;
    let base = std::env::var("HARNESS_ANTHROPIC_BASE_URL").unwrap_or_else(|_| "https://api.anthropic.com/v1".into());
    let body = json!({
        "model": cfg.model(),
        "max_tokens": 8192,
        "system": prompt,
        "messages": [{"role": "user", "content": text}],
        "output_config": {"format": {"type": "json_schema", "schema": schema}},
    });
    let r = post(
        &format!("{base}/messages"),
        &[("x-api-key", key), ("anthropic-version", "2023-06-01".into())],
        &body,
        timeout,
        anthropic_timing,
    )?;
    let v = &r.body;
    let mut reply = Reply {
        text: None,
        refusal: None,
        usage: anthropic_usage(&v["usage"]),
        server_ms: r.server_ms,
    };
    if v["stop_reason"] == "max_tokens" {
        reply.refusal = Some("Anthropic summary was cut at max_tokens".into());
        return Ok(reply);
    }
    if v["stop_reason"] == "refusal" {
        reply.refusal = Some("Anthropic refused to summarize".into());
        return Ok(reply);
    }
    reply.text = v["content"].as_array().into_iter().flatten().find_map(|c| {
        (c["type"] == "text")
            .then(|| c["text"].as_str().map(String::from))
            .flatten()
    });
    if reply.text.is_none() {
        reply.refusal = Some("Anthropic response has no text".into());
    }
    Ok(reply)
}

pub fn call(cfg: &Summary, prompt: &str, text: &str, schema: &Value, timeout: Duration) -> Result<Reply> {
    match cfg.provider.as_str() {
        "openai" => openai(cfg, prompt, text, schema, timeout),
        "anthropic" => anthropic(cfg, prompt, text, schema, timeout),
        p => Err(anyhow!("unknown summary provider {p}")),
    }
}

/// Measures one attempt, from the first byte sent to the last received.
pub fn timed<T>(f: impl FnOnce() -> T) -> (T, u64) {
    let start = Instant::now();
    let out = f();
    (out, start.elapsed().as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real `usage` objects of 2026-11-29: a request that wrote 4513 tokens
    /// to the OpenAI cache, and an Anthropic one that read 6003 from it and
    /// thought for 42 of its 46 output tokens.
    #[test]
    fn both_providers_map_to_one_shape() {
        let o = json!({"input_tokens": 4516, "input_tokens_details": {"cache_write_tokens": 4513,
            "cache_write_tokens_details": {"ttl_12h_tokens": 0, "ttl_30m_tokens": 4513}, "cached_tokens": 0},
            "output_tokens": 5, "output_tokens_details": {"reasoning_tokens": 0}, "total_tokens": 4521});
        let u = openai_usage(&o);
        assert_eq!(u["input"], 4516);
        assert_eq!(u["cached"], 0);
        assert_eq!(u["cache_write"], 4513);
        assert_eq!(u["output"], 5);
        assert_eq!(u["reasoning"], 0);
        assert_eq!(u["raw"], o);

        let a = json!({"input_tokens": 15, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 6003,
            "cache_creation": {"ephemeral_5m_input_tokens": 0, "ephemeral_1h_input_tokens": 0},
            "output_tokens": 46, "output_tokens_details": {"thinking_tokens": 42}, "service_tier": "standard"});
        let u = anthropic_usage(&a);
        assert_eq!(u["input"], 6018);
        assert_eq!(u["cached"], 6003);
        assert_eq!(u["cache_write"], 0);
        assert_eq!(u["output"], 46);
        assert_eq!(u["reasoning"], 42);
        for u in [openai_usage(&o), anthropic_usage(&a)] {
            assert!(u["cached"].as_u64() <= u["input"].as_u64());
            assert!(u["reasoning"].as_u64() <= u["output"].as_u64());
        }
    }

    #[test]
    fn a_counter_not_returned_stays_absent() {
        let u = anthropic_usage(&json!({"input_tokens": 10, "output_tokens": 3}));
        assert_eq!(u["input"], 10);
        assert!(u.get("cached").is_none());
        assert!(u.get("reasoning").is_none());
        assert!(openai_usage(&Value::Null).is_null());
    }

    #[test]
    fn server_time_from_headers() {
        assert_eq!(openai_timing("openai-processing-ms", "1843"), Some(1843));
        assert_eq!(openai_timing("x-other", "1843"), None);
        assert_eq!(
            anthropic_timing("server-timing", "x-originResponse;dur=1688"),
            Some(1688)
        );
        assert_eq!(
            anthropic_timing("Server-Timing", "cdn;dur=3, x-originResponse;desc=x;dur=12.6"),
            Some(13)
        );
        assert_eq!(anthropic_timing("server-timing", "cdn;dur=3"), None);
    }
}
