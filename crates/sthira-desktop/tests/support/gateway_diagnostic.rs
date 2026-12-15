//! Shared test-only gateway response metadata; never persist transport bodies.
use serde_json::{json, Value};
use std::time::Duration;

pub fn safe_tag(value: Option<&Value>, secret: Option<&str>) -> Value {
    value.and_then(Value::as_str).map_or(Value::Null, |value| {
        let lower = value.to_ascii_lowercase();
        if [
            "bearer",
            "api_key",
            "api-key",
            "apikey",
            "access_token",
            "refresh_token",
            "token=",
            "authorization",
            "client_secret",
            "password",
            "sk-",
            "sk_",
            "gsk_",
            "aiza",
            "ghp_",
            "github_pat_",
            "hf_",
            "xoxb-",
            "xoxa-",
            "xoxp-",
            "xoxr-",
            "xoxs-",
        ]
        .iter()
        .any(|marker| lower.contains(marker))
            || (lower.contains("eyj") && lower.matches('.').count() >= 2)
        {
            return json!("[REDACTED]");
        }
        let redacted = match secret.filter(|key| !key.is_empty()) {
            Some(key) => value.replace(key, "[REDACTED]"),
            None => value.to_owned(),
        };
        json!(redacted
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect::<String>())
    })
}

fn value_shape(value: Option<&Value>) -> Value {
    match value {
        None => json!({"type":"missing"}),
        Some(Value::Null) => json!({"type":"null"}),
        Some(Value::String(text)) => json!({"type":"string","chars":text.chars().count()}),
        Some(Value::Array(items)) => json!({"type":"array","items":items.len()}),
        Some(Value::Object(fields)) => json!({"type":"object","fields":fields.len()}),
        Some(Value::Bool(_)) => json!({"type":"boolean"}),
        Some(Value::Number(_)) => json!({"type":"number"}),
    }
}

pub fn diagnostic_summary(body: &Value, secret: Option<&str>) -> Value {
    let choices = body["choices"].as_array();
    let summarized = choices.into_iter().flatten().take(8).map(|choice| {
        let message = &choice["message"];
        let content = message.get("content");
        let mut content_shape = value_shape(content);
        let text = match content {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Array(parts)) => {
                content_shape["parts"] = json!(parts.iter().take(32).map(|part| json!({
                    "type":safe_tag(part.get("type"), secret),
                    "text_chars":part["text"].as_str().map(|text|text.chars().count()),
                })).collect::<Vec<_>>());
                parts.iter().filter_map(|part|part["text"].as_str()).collect::<String>()
            },
            _ => String::new(),
        };
        let normalized = text.trim();
        let normalized = normalized.strip_prefix("```json").or_else(||normalized.strip_prefix("```"))
            .and_then(|text|text.strip_suffix("```" )).unwrap_or(normalized).trim();
        json!({
            "content":content_shape,
            "adapter_string_content":content.and_then(Value::as_str).is_some_and(|text|!text.trim().is_empty()),
            "plain_ready":normalized == "READY",
            "tiny_json_matches":serde_json::from_str::<Value>(normalized).ok() == Some(json!({"ok":true})),
            "finish_reason":safe_tag(choice.get("finish_reason"), secret),
            "reasoning_content":value_shape(message.get("reasoning_content")),
            "reasoning":value_shape(message.get("reasoning")),
            "refusal":value_shape(message.get("refusal")),
            "tool_calls":value_shape(message.get("tool_calls")),
        })
    }).collect::<Vec<_>>();
    let mut usage = serde_json::Map::new();
    for field in [
        "prompt_tokens",
        "completion_tokens",
        "total_tokens",
        "input_tokens",
        "output_tokens",
        "reasoning_tokens",
    ] {
        if body["usage"][field].as_u64().is_some() {
            usage.insert(field.into(), body["usage"][field].clone());
        }
    }
    for field in ["prompt_tokens_details", "completion_tokens_details"] {
        let mut details = serde_json::Map::new();
        for count in [
            "cached_tokens",
            "audio_tokens",
            "reasoning_tokens",
            "accepted_prediction_tokens",
            "rejected_prediction_tokens",
        ] {
            if body["usage"][field][count].as_u64().is_some() {
                details.insert(count.into(), body["usage"][field][count].clone());
            }
        }
        if !details.is_empty() {
            usage.insert(field.into(), Value::Object(details));
        }
    }
    let known_fields = [
        "choices",
        "candidates",
        "model",
        "usage",
        "error",
        "output",
        "response",
        "object",
    ]
    .into_iter()
    .filter(|field| body.get(*field).is_some())
    .collect::<Vec<_>>();
    json!({
        "known_envelope_fields":known_fields,
        "choices_count":choices.map(Vec::len),
        "choices":summarized,
        "candidates_count":body["candidates"].as_array().map(Vec::len),
        "candidate_finish_reason":safe_tag(body.pointer("/candidates/0/finishReason"), secret),
        "model":safe_tag(body.get("model"), secret),
        "model_identity_limit":"Gateway-reported field; actual upstream identity is not independently verified.",
        "usage":usage,
        "error":{"present":body.get("error").is_some(),"code":safe_tag(body.pointer("/error/code"),secret),"type":safe_tag(body.pointer("/error/type"),secret)},
    })
}

pub async fn probe_bytes(
    client: &reqwest::Client,
    url: &str,
    payload: &[u8],
    secret: Option<&str>,
    limit: Duration,
) -> Value {
    let started = tokio::time::Instant::now();
    let mut retained = json!({"limit_seconds":limit.as_secs(),"body_capture_limit_bytes":262_144});
    let work = async {
        let mut request = client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(payload.to_vec());
        if let Some(key) = secret {
            request = request.bearer_auth(key);
        }
        let mut response = match request.send().await {
            Ok(response) => response,
            Err(error) => {
                retained["transport_error"] = json!(if error.is_timeout() {
                    "timeout"
                } else if error.is_connect() {
                    "connection"
                } else {
                    "request"
                });
                return;
            }
        };
        retained["http_status"] = json!(response.status().as_u16());
        retained["content_type"] = safe_tag(
            response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .map(|text| json!(text))
                .as_ref(),
            secret,
        );
        let mut body = Vec::new();
        while let Some(chunk) = match response.chunk().await {
            Ok(chunk) => chunk,
            Err(error) => {
                retained["body_error"] = json!(if error.is_timeout() {
                    "timeout"
                } else {
                    "read"
                });
                return;
            }
        } {
            let available = 262_144usize.saturating_sub(body.len());
            body.extend_from_slice(&chunk[..chunk.len().min(available)]);
            if chunk.len() > available {
                retained["body_truncated"] = json!(true);
                break;
            }
        }
        retained["body_bytes_captured"] = json!(body.len());
        match serde_json::from_slice::<Value>(&body) {
            Ok(value) => {
                retained["json_recognized"] = json!(true);
                retained["response"] = diagnostic_summary(&value, secret);
            }
            Err(_) => {
                retained["json_recognized"] = json!(false);
            }
        }
        // No response text, request body, error message or credential is retained.
    };
    if tokio::time::timeout(limit, work).await.is_err() {
        retained["transport_error"] = json!("timeout");
    }
    retained["elapsed_ms"] = json!(started.elapsed().as_millis());
    retained
}
