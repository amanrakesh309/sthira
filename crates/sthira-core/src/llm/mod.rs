pub mod anthropic;
pub mod autodiscover;
pub mod dispatcher;
pub mod endpoints;
pub mod lifecycle;
pub mod local_resume;
pub mod models;
pub mod page_blocks;
pub mod streaming;

pub use anthropic::AnthropicProvider;
pub use autodiscover::{discover_local_ollama_models, sync_discovered_models};
pub use dispatcher::{resolve_model_provider, resolve_model_provider_with_policy, ResolvedModel};
pub use lifecycle::*;
pub use models::*;
pub use streaming::*;

use crate::{CoreError, Locality, ModelProvider};
use async_trait::async_trait;
use serde::{
    ser::{SerializeMap, SerializeSeq},
    Serialize,
};
use serde_json::Value;

// serde_json::Value sorts property names. Local structured grammars can choose
// an optional-field action before seeing the discriminator. Keep the complete
// schema and emit each validated AgentAction tag first on the selected local wire.
#[derive(Clone, Copy)]
enum SchemaPosition {
    Unchanged,
    OpenAiRequest,
    ResponseFormat,
    JsonSchema,
    ActionRoot,
    Variants,
    Variant,
    Properties,
}
struct DiscriminatorFirstJson<'a> {
    value: &'a Value,
    position: SchemaPosition,
}
impl<'a> DiscriminatorFirstJson<'a> {
    fn new(value: &'a Value) -> Self {
        Self {
            value,
            position: if is_tagged_agent_action_schema(value) {
                SchemaPosition::ActionRoot
            } else {
                SchemaPosition::Unchanged
            },
        }
    }
    fn openai_request(value: &'a Value, local: bool) -> Self {
        let structured_action = local
            && value
                .pointer("/response_format/type")
                .and_then(Value::as_str)
                == Some("json_schema")
            && value
                .pointer("/response_format/json_schema/schema")
                .is_some_and(is_tagged_agent_action_schema);
        Self {
            value,
            position: if structured_action {
                SchemaPosition::OpenAiRequest
            } else {
                SchemaPosition::Unchanged
            },
        }
    }
}
fn is_tagged_agent_action_schema(schema: &Value) -> bool {
    if schema.get("title").and_then(Value::as_str) != Some("AgentAction") {
        return false;
    }
    let Some(variants) = schema.get("oneOf").and_then(Value::as_array) else {
        return false;
    };
    if variants.is_empty() {
        return false;
    }
    let mut tags = std::collections::HashSet::new();
    variants.iter().all(|variant| {
        if variant.get("type").and_then(Value::as_str) != Some("object")
            || variant.get("additionalProperties") != Some(&Value::Bool(false))
            || !variant
                .get("required")
                .and_then(Value::as_array)
                .is_some_and(|required| required.iter().any(|field| field.as_str() == Some("type")))
        {
            return false;
        }
        let Some(tag) = variant.pointer("/properties/type") else {
            return false;
        };
        if tag.get("type").and_then(Value::as_str) != Some("string") {
            return false;
        }
        let name = match (tag.get("const"), tag.get("enum")) {
            (Some(Value::String(name)), None) => Some(name.as_str()),
            (None, Some(Value::Array(values))) if values.len() == 1 => values[0].as_str(),
            (Some(Value::String(name)), Some(Value::Array(values)))
                if values.len() == 1 && values[0].as_str() == Some(name.as_str()) =>
            {
                Some(name.as_str())
            }
            _ => None,
        };
        name.is_some_and(|name| !name.is_empty() && tags.insert(name))
    })
}
impl Serialize for DiscriminatorFirstJson<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use SchemaPosition::*;
        if matches!(self.position, Unchanged) {
            return self.value.serialize(serializer);
        }
        if matches!(self.position, Variants) {
            let variants = self
                .value
                .as_array()
                .ok_or_else(|| serde::ser::Error::custom("Invalid action variants"))?;
            let mut sequence = serializer.serialize_seq(Some(variants.len()))?;
            for value in variants {
                sequence.serialize_element(&Self {
                    value,
                    position: Variant,
                })?;
            }
            return sequence.end();
        }
        let fields = self
            .value
            .as_object()
            .ok_or_else(|| serde::ser::Error::custom("Invalid action schema object"))?;
        let mut map = serializer.serialize_map(Some(fields.len()))?;
        if matches!(self.position, Properties) {
            if let Some(discriminator) = fields.get("type") {
                map.serialize_entry("type", discriminator)?;
            }
        }
        for (key, value) in fields {
            if matches!(self.position, Properties) && key == "type" {
                continue;
            }
            let position = match (self.position, key.as_str()) {
                (OpenAiRequest, "response_format") => ResponseFormat,
                (ResponseFormat, "json_schema") => JsonSchema,
                (JsonSchema, "schema") => ActionRoot,
                (ActionRoot, "oneOf") => Variants,
                (Variant, "properties") => Properties,
                _ => Unchanged,
            };
            map.serialize_entry(key, &Self { value, position })?;
        }
        map.end()
    }
}
#[derive(Serialize)]
struct OllamaStructuredRequest<'a> {
    // Keep the request's prior key order; only the format properties order changes.
    format: DiscriminatorFirstJson<'a>,
    model: &'a str,
    options: Value,
    prompt: &'a str,
    stream: bool,
    system: &'a str,
    think: bool,
}

pub struct OllamaProvider {
    model_name: String,
    host: String,
    locality: Locality,
    client: reqwest::Client,
    embed_model: String,
    api_key: Option<String>,
    policy: RequestPolicy,
}

impl OllamaProvider {
    pub fn new(model_name: impl Into<String>, locality: Locality) -> Self {
        let host =
            std::env::var("OLLAMA_HOST").unwrap_or_else(|_| "http://localhost:11434".to_string());
        let embed_model =
            std::env::var("OLLAMA_EMBED_MODEL").unwrap_or_else(|_| "bge-m3:latest".to_string());
        let policy = RequestPolicy::standard();
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(policy.connect_timeout)
            .build()
            .unwrap_or_default();

        Self {
            model_name: model_name.into(),
            host: host.trim_end_matches('/').to_string(),
            locality,
            client,
            embed_model,
            api_key: None,
            policy,
        }
    }

    pub fn with_host(
        model_name: impl Into<String>,
        host: impl Into<String>,
        locality: Locality,
    ) -> Self {
        let embed_model =
            std::env::var("OLLAMA_EMBED_MODEL").unwrap_or_else(|_| "bge-m3:latest".to_string());
        let policy = RequestPolicy::standard();
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(policy.connect_timeout)
            .build()
            .unwrap_or_default();

        Self {
            model_name: model_name.into(),
            host: host.into().trim_end_matches('/').to_string(),
            locality,
            client,
            embed_model,
            api_key: None,
            policy,
        }
    }

    pub fn with_policy(mut self, policy: RequestPolicy) -> Self {
        self.policy = policy;
        self.client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(policy.connect_timeout)
            .build()
            .unwrap_or_default();
        self
    }

    pub fn with_api_key(mut self, api_key: impl Into<String>) -> Self {
        let key = api_key.into();
        self.api_key = (!key.is_empty()).then_some(key);
        self
    }

    pub fn with_embed_model(mut self, embed_model: impl Into<String>) -> Self {
        self.embed_model = embed_model.into();
        self
    }
}

#[async_trait]
impl ModelProvider for OllamaProvider {
    fn id(&self) -> &str {
        &self.model_name
    }

    fn locality(&self) -> Locality {
        self.locality
    }

    async fn generate_json(
        &self,
        schema: &Value,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Result<String, CoreError> {
        let url = endpoints::ollama_api_url(&self.host, "generate");
        let schema_str = serde_json::to_string(schema).unwrap_or_else(|_| "{}".to_string());
        // Only the epistemic root envelope uses this example. Research schema
        // titles and nested definitions can contain the same extraction names.
        let concise_example = if schema.get("title").and_then(Value::as_str)
            == Some("ExtractionOutput")
            && matches!(
                schema
                    .pointer("/properties/nodes/items/$ref")
                    .and_then(Value::as_str),
                Some("#/definitions/RawExtractedNode" | "#/$defs/RawExtractedNode")
            ) {
            "\nExpected format example: {\"nodes\": [{\"node_type\": \"decision\", \"statement\": \"...\", \"quote\": \"...\"}]}"
        } else {
            ""
        };
        let augmented_system = format!(
            "{system_prompt}\n\nRespond strictly with valid JSON conforming to the following JSON schema:\n{schema_str}{concise_example}"
        );

        let req_body = OllamaStructuredRequest {
            format: DiscriminatorFirstJson::new(schema),
            model: &self.model_name,
            options: serde_json::json!({ "temperature": 0 }),
            prompt: user_prompt,
            stream: false,
            system: &augmented_system,
            // Structured calls need the lowest thinking level, not a reasoning stream.
            think: false,
        };

        let mut request = self
            .client
            .post(&url)
            .timeout(self.policy.generation_budget)
            .json(&req_body);
        if let Some(key) = &self.api_key {
            request = request.bearer_auth(key);
        }
        let resp = request.send().await.map_err(|e| {
            let kind = classify_reqwest_error(&e, &self.policy);
            CoreError::Request(kind)
        })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let err_text = crate::credentials::redact_key(
                resp.text().await.unwrap_or_default(),
                self.api_key.as_deref(),
            );
            if status == reqwest::StatusCode::NOT_FOUND && err_text.trim() == "404 page not found" {
                return Err(CoreError::Model("Ollama's generation endpoint was not found. Check the server address and API format in Settings → AI & Models. Your inquiry is still saved.".into()));
            }
            return Err(CoreError::Request(RequestErrorKind::HttpStatus {
                status: status.as_u16(),
                message: err_text,
            }));
        }

        let resp_json: Value = resp.json().await.map_err(|e| {
            if e.is_timeout() {
                CoreError::Request(RequestErrorKind::GenerationDeadline {
                    limit: self.policy.generation_budget,
                })
            } else {
                CoreError::Request(RequestErrorKind::MalformedResponse {
                    details: e.to_string(),
                })
            }
        })?;

        let raw_text = resp_json
            .get("response")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        if raw_text.trim().is_empty() {
            return Err(CoreError::Request(RequestErrorKind::EmptyResponse));
        }

        let cleaned = clean_json_fences(raw_text);
        Ok(cleaned.to_string())
    }

    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        let url = endpoints::ollama_api_url(&self.host, "embed");
        let req_body = serde_json::json!({
            "model": self.embed_model,
            "input": texts
        });

        let mut request = self.client.post(&url).json(&req_body);
        if let Some(key) = &self.api_key {
            request = request.bearer_auth(key);
        }
        let resp = request
            .send()
            .await
            .map_err(|e| CoreError::Model(format!("Ollama embed request failed: {e}")))?;

        if !resp.status().is_success() {
            let dim = 128;
            let mut fallback = Vec::with_capacity(texts.len());
            for text in texts {
                let mut vec = vec![0.0f32; dim];
                for (i, b) in text.as_bytes().iter().enumerate() {
                    vec[i % dim] += *b as f32 / 255.0;
                }
                let norm: f32 = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
                if norm > 0.0 {
                    for v in &mut vec {
                        *v /= norm;
                    }
                }
                fallback.push(vec);
            }
            return Ok(fallback);
        }

        let resp_json: Value = resp
            .json()
            .await
            .map_err(|e| CoreError::Model(format!("Ollama embed invalid response: {e}")))?;

        if let Some(arr) = resp_json.get("embeddings").and_then(|v| v.as_array()) {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                if let Some(nums) = item.as_array() {
                    let vec: Vec<f32> = nums
                        .iter()
                        .filter_map(|n| n.as_f64().map(|f| f as f32))
                        .collect();
                    out.push(vec);
                }
            }
            return Ok(out);
        }

        Err(CoreError::Model(
            "Ollama embed response missing embeddings field".to_string(),
        ))
    }
}

pub struct OpenAiCompatibleProvider {
    model_name: String,
    base_url: String,
    api_key: String,
    locality: Locality,
    client: reqwest::Client,
    policy: RequestPolicy,
}

impl OpenAiCompatibleProvider {
    pub fn new(model_name: impl Into<String>, locality: Locality) -> Self {
        let base_url = std::env::var("OPENAI_API_BASE")
            .unwrap_or_else(|_| "https://api.openai.com/v1".to_string());
        let api_key = std::env::var("OPENAI_API_KEY").unwrap_or_default();
        let policy = RequestPolicy::standard();
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(policy.connect_timeout)
            .build()
            .unwrap_or_default();

        Self {
            model_name: model_name.into(),
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key,
            locality,
            client,
            policy,
        }
    }

    pub fn with_credentials(
        model_name: impl Into<String>,
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        locality: Locality,
    ) -> Self {
        let policy = RequestPolicy::standard();
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(policy.connect_timeout)
            .build()
            .unwrap_or_default();

        Self {
            model_name: model_name.into(),
            base_url: base_url.into().trim_end_matches('/').to_string(),
            api_key: api_key.into(),
            locality,
            client,
            policy,
        }
    }

    pub fn with_policy(mut self, policy: RequestPolicy) -> Self {
        self.policy = policy;
        self.client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(policy.connect_timeout)
            .build()
            .unwrap_or_default();
        self
    }
}

fn is_loopback_model_endpoint(endpoint: &str) -> bool {
    reqwest::Url::parse(endpoint).ok().is_some_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some_and(|host| {
                host == "localhost"
                    || host
                        .trim_matches(['[', ']'])
                        .parse::<std::net::IpAddr>()
                        .is_ok_and(|ip| ip.is_loopback())
            })
    })
}

#[cfg(test)]
mod local_endpoint_tests {
    use super::{is_loopback_model_endpoint, DiscriminatorFirstJson};
    #[test]
    fn remote_response_format_serialization_stays_byte_identical() {
        let schema = serde_json::json!({"title":"AgentAction","oneOf":[{"type":"object","additionalProperties":false,"properties":{"summary":{"type":"string"},"type":{"type":"string","enum":["finish"]}},"required":["type","summary"]}]});
        for response_format in [
            serde_json::json!({"type":"json_object"}),
            serde_json::json!({"type":"json_schema","json_schema":{"name":"unchanged","schema":schema}}),
        ] {
            let body = serde_json::json!({"model":"remote-selected-model","messages":[{"role":"user","content":"Unchanged message"}],"response_format":response_format});
            assert_eq!(
                serde_json::to_string(&DiscriminatorFirstJson::openai_request(&body, false))
                    .unwrap(),
                serde_json::to_string(&body).unwrap()
            );
        }
    }
    #[test]
    fn local_generation_options_are_limited_to_actual_loopback_hosts() {
        for endpoint in [
            "http://localhost:47831/v1",
            "http://127.0.0.1:1234/v1",
            "http://[::1]:1234/v1",
        ] {
            assert!(is_loopback_model_endpoint(endpoint));
        }
        for endpoint in [
            "https://api.openai.com/v1",
            "http://localhost.example/v1",
            "http://localhost@remote.example/v1",
            "not a URL",
        ] {
            assert!(!is_loopback_model_endpoint(endpoint));
        }
    }
}

#[async_trait]
impl ModelProvider for OpenAiCompatibleProvider {
    fn id(&self) -> &str {
        &self.model_name
    }

    fn locality(&self) -> Locality {
        self.locality
    }

    async fn generate_json(
        &self,
        schema: &Value,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Result<String, CoreError> {
        let url = format!("{}/chat/completions", self.base_url);
        let augmented_system = format!(
            "{}\n\nYou MUST respond ONLY with valid JSON conforming to this schema:\n{}",
            system_prompt, schema
        );

        let req_body = serde_json::json!({
            "model": self.model_name,
            "messages": [
                { "role": "system", "content": augmented_system },
                { "role": "user", "content": user_prompt }
            ],
            "response_format": { "type": "json_object" }
        });

        let local_schema = is_loopback_model_endpoint(&self.base_url);
        let mut local_body = req_body.clone();
        if local_schema {
            local_body["response_format"] = serde_json::json!({"type":"json_schema","json_schema":{"name":"sthira_response","strict":false,"schema":schema}});
            local_body["chat_template_kwargs"] = serde_json::json!({"enable_thinking":false});
            local_body["temperature"] = serde_json::json!(0);
            local_body["max_tokens"] = serde_json::json!(8192);
        }
        let request = |body: &Value| {
            let mut req = self
                .client
                .post(&url)
                .json(&DiscriminatorFirstJson::openai_request(body, local_schema));
            if !self.api_key.is_empty() {
                req = req.header("Authorization", format!("Bearer {}", self.api_key));
            }
            if self.base_url.contains("openrouter.ai") {
                req = req
                    .header("HTTP-Referer", "https://sthira.local")
                    .header("X-Title", "Sthira");
            }
            req.timeout(self.policy.generation_budget)
        };

        let mut resp = request(&local_body).send().await.map_err(|e| {
            let kind = classify_reqwest_error(&e, &self.policy);
            CoreError::Request(kind)
        })?;

        // Older loopback servers may implement JSON-object mode only. Negotiate
        // once on an explicit unsupported-parameter rejection, on this same
        // selected connection. Never retry auth, generation or network failures.
        if local_schema && resp.status() == reqwest::StatusCode::BAD_REQUEST {
            let message = crate::credentials::redact_key(
                resp.text().await.unwrap_or_default(),
                Some(&self.api_key),
            );
            let lower = message.to_ascii_lowercase();
            let unsupported = [
                "unsupported",
                "not supported",
                "unrecognized",
                "unknown",
                "unexpected",
            ]
            .iter()
            .any(|word| lower.contains(word));
            let parameter = [
                "response_format",
                "json_schema",
                "chat_template_kwargs",
                "enable_thinking",
                "max_tokens",
                "temperature",
            ]
            .iter()
            .any(|word| lower.contains(word));
            if !(unsupported && parameter) {
                return Err(CoreError::Request(RequestErrorKind::HttpStatus {
                    status: 400,
                    message,
                }));
            }
            resp = request(&req_body)
                .send()
                .await
                .map_err(|e| CoreError::Request(classify_reqwest_error(&e, &self.policy)))?;
        }

        if !resp.status().is_success() {
            let status = resp.status();
            let err_text = crate::credentials::redact_key(
                resp.text().await.unwrap_or_default(),
                Some(&self.api_key),
            );
            return Err(CoreError::Request(RequestErrorKind::HttpStatus {
                status: status.as_u16(),
                message: err_text,
            }));
        }

        let resp_json: Value = resp.json().await.map_err(|e| {
            if e.is_timeout() {
                CoreError::Request(RequestErrorKind::GenerationDeadline {
                    limit: self.policy.generation_budget,
                })
            } else {
                CoreError::Request(RequestErrorKind::MalformedResponse {
                    details: e.to_string(),
                })
            }
        })?;

        let content = resp_json
            .get("choices")
            .and_then(|c| c.as_array())
            .and_then(|arr| arr.first())
            .and_then(|ch| ch.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        if content.trim().is_empty() {
            return Err(CoreError::Request(RequestErrorKind::EmptyResponse));
        }

        let cleaned = clean_json_fences(content);
        Ok(cleaned.to_string())
    }

    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        let dim = 128;
        let mut fallback = Vec::with_capacity(texts.len());
        for text in texts {
            let mut vec = vec![0.0f32; dim];
            for (i, b) in text.as_bytes().iter().enumerate() {
                vec[i % dim] += *b as f32 / 255.0;
            }
            let norm: f32 = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
            if norm > 0.0 {
                for v in &mut vec {
                    *v /= norm;
                }
            }
            fallback.push(vec);
        }
        Ok(fallback)
    }
}

fn clean_json_fences(raw: &str) -> &str {
    let mut text = raw.trim();
    // A valid response may itself contain Markdown fences or </think> in a
    // document string. Never interpret those characters as response wrappers.
    if serde_json::from_str::<Value>(text).is_ok() {
        return text;
    }
    if text.starts_with("<think>") {
        if let Some(end_think) = text.find("</think>") {
            text = text[end_think + 8..].trim();
        }
    }
    if let Some(body) = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
    {
        if let Some(body) = body.trim().strip_suffix("```") {
            text = body.trim();
        }
    }
    // Parse the first top-level object/array, respecting escaped document text
    // and nesting, rather than looking for a closing fence inside JSON strings.
    if let Some(start) = text.find(['{', '[']) {
        let mut values = serde_json::Deserializer::from_str(&text[start..]).into_iter::<Value>();
        if let Some(Ok(value)) = values.next() {
            if value.is_object() || value.is_array() {
                return &text[start..start + values.byte_offset()];
            }
        }
    }
    text
}

#[cfg(test)]
mod json_wrapper_tests {
    use super::clean_json_fences;
    #[test]
    fn preserves_embedded_document_fences_and_thinking_delimiters() {
        let json = serde_json::json!({"content_md":r#"Before </think> ```json "literal"
```widget:plan
{"title":"Review"}
```
After"#})
        .to_string();
        for wrapped in [
            json.clone(),
            format!("```json\n{json}\n```"),
            format!("<think>Check shape</think>\n```json\n{json}\n```"),
            format!("Response:\n{json}\nEnd."),
        ] {
            assert_eq!(clean_json_fences(&wrapped), json);
        }
        let array =
            serde_json::json!([{"text":"[nested] {braces} ```widget:decision"}]).to_string();
        assert_eq!(clean_json_fences(&format!("```json\n{array}\n```")), array);
        assert_eq!(clean_json_fences("{\"broken\":"), "{\"broken\":");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskTier {
    FastLocal,
    SynthesisPrimary,
    DeepReview,
}

pub struct TieredModelProvider {
    fast_local: std::sync::Arc<dyn ModelProvider>,
    synthesis_primary: std::sync::Arc<dyn ModelProvider>,
    deep_review: std::sync::Arc<dyn ModelProvider>,
}

impl TieredModelProvider {
    pub fn new(
        fast_local: std::sync::Arc<dyn ModelProvider>,
        synthesis_primary: std::sync::Arc<dyn ModelProvider>,
        deep_review: std::sync::Arc<dyn ModelProvider>,
    ) -> Self {
        Self {
            fast_local,
            synthesis_primary,
            deep_review,
        }
    }

    pub fn from_env() -> Self {
        let host =
            std::env::var("OLLAMA_HOST").unwrap_or_else(|_| "http://localhost:11434".to_string());

        let fast_local_model = std::env::var("STHIRA_FAST_LOCAL_MODEL")
            .unwrap_or_else(|_| "llama3.2:latest".to_string());
        let synthesis_model = std::env::var("STHIRA_SYNTHESIS_MODEL")
            .unwrap_or_else(|_| "gemma4:31b-cloud".to_string());
        let deep_review_model = std::env::var("STHIRA_DEEP_REVIEW_MODEL")
            .unwrap_or_else(|_| "gpt-oss:120b-cloud".to_string());

        let fast_local = std::sync::Arc::new(OllamaProvider::with_host(
            fast_local_model,
            &host,
            Locality::Local,
        ));
        let synthesis_primary = std::sync::Arc::new(OllamaProvider::with_host(
            synthesis_model,
            &host,
            Locality::Cloud,
        ));
        let deep_review = std::sync::Arc::new(OllamaProvider::with_host(
            deep_review_model,
            &host,
            Locality::Cloud,
        ));

        Self::new(fast_local, synthesis_primary, deep_review)
    }

    pub fn fast_local(&self) -> std::sync::Arc<dyn ModelProvider> {
        std::sync::Arc::clone(&self.fast_local)
    }

    pub fn synthesis_primary(&self) -> std::sync::Arc<dyn ModelProvider> {
        std::sync::Arc::clone(&self.synthesis_primary)
    }

    pub fn deep_review(&self) -> std::sync::Arc<dyn ModelProvider> {
        std::sync::Arc::clone(&self.deep_review)
    }

    pub async fn generate_for_task(
        &self,
        tier: TaskTier,
        schema: &Value,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Result<String, CoreError> {
        match tier {
            TaskTier::FastLocal => {
                match self
                    .fast_local
                    .generate_json(schema, system_prompt, user_prompt)
                    .await
                {
                    Ok(res) => Ok(res),
                    Err(e) => self
                        .synthesis_primary
                        .generate_json(schema, system_prompt, user_prompt)
                        .await
                        .map_err(|_| e),
                }
            }
            TaskTier::SynthesisPrimary => {
                match self
                    .synthesis_primary
                    .generate_json(schema, system_prompt, user_prompt)
                    .await
                {
                    Ok(res) => Ok(res),
                    Err(_) => {
                        // Automatic fallback to fast_local if cloud is unreachable
                        self.fast_local
                            .generate_json(schema, system_prompt, user_prompt)
                            .await
                    }
                }
            }
            TaskTier::DeepReview => {
                match self
                    .deep_review
                    .generate_json(schema, system_prompt, user_prompt)
                    .await
                {
                    Ok(res) => Ok(res),
                    Err(_) => {
                        match self
                            .synthesis_primary
                            .generate_json(schema, system_prompt, user_prompt)
                            .await
                        {
                            Ok(res) => Ok(res),
                            Err(_) => {
                                self.fast_local
                                    .generate_json(schema, system_prompt, user_prompt)
                                    .await
                            }
                        }
                    }
                }
            }
        }
    }
}

#[async_trait]
impl ModelProvider for TieredModelProvider {
    fn id(&self) -> &str {
        "tiered-model-provider"
    }

    fn locality(&self) -> Locality {
        self.synthesis_primary.locality()
    }

    async fn generate_json(
        &self,
        schema: &Value,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Result<String, CoreError> {
        let sys_lower = system_prompt.to_lowercase();
        let user_lower = user_prompt.to_lowercase();
        let schema_str = schema.to_string();

        let tier = if sys_lower.contains("router")
            || sys_lower.contains("classify the user")
            || schema_str.contains("RouterPlan")
        {
            TaskTier::FastLocal
        } else if sys_lower.contains("level 2")
            || user_lower.contains("level 2")
            || sys_lower.contains("expanded review")
            || user_lower.contains("deep review")
        {
            TaskTier::DeepReview
        } else {
            TaskTier::SynthesisPrimary
        };

        self.generate_for_task(tier, schema, system_prompt, user_prompt)
            .await
    }

    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        match self.fast_local.embed(texts).await {
            Ok(v) => Ok(v),
            Err(_) => self.synthesis_primary.embed(texts).await,
        }
    }
}
