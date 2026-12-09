//! Explicit hosted search adapters. Model endpoints never supply search access.
use super::{
    check_json_error_payload, classify_reqwest_error, SearchError, SearchProvider, SearchResultItem,
};
use async_trait::async_trait;
use std::time::{Duration, SystemTime};

pub const KEENABLE_SEARCH_ENDPOINT: &str = "https://api.keenable.ai/v1/search/public";
pub const OLLAMA_SEARCH_ENDPOINT: &str = "https://ollama.com/api/web_search";
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostedSearchKind {
    Keenable,
    Ollama,
}
impl HostedSearchKind {
    fn id(self) -> &'static str {
        match self {
            Self::Keenable => "keenable_public",
            Self::Ollama => "ollama_search",
        }
    }
}

pub struct HostedSearchProvider {
    kind: HostedSearchKind,
    endpoint_url: String,
    api_key: Option<String>,
}
impl HostedSearchProvider {
    /// The factory restricts persisted configurations to the reviewed official endpoints.
    pub fn new(kind: HostedSearchKind, endpoint_url: String, api_key: Option<String>) -> Self {
        Self {
            kind,
            endpoint_url,
            api_key,
        }
    }
}

/// Convert Retry-After to guidance only. No timer or automatic retry is scheduled.
pub fn parse_retry_after(value: &str, now: SystemTime) -> Option<u64> {
    let value = value.trim();
    if let Ok(seconds) = value.parse::<u64>() {
        return (seconds > 0).then_some(seconds);
    }
    httpdate::parse_http_date(value)
        .ok()?
        .duration_since(now)
        .ok()
        .and_then(|duration| {
            let seconds = duration
                .as_secs()
                .saturating_add(u64::from(duration.subsec_nanos() > 0));
            (seconds > 0).then_some(seconds)
        })
}

/// Absolute retry times are relative to the responding service's Date header.
/// Without that reference, only a duration can supply reliable retry guidance.
pub(super) fn parse_retry_after_headers(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    let value = headers.get("Retry-After")?.to_str().ok()?.trim();
    if let Ok(seconds) = value.parse::<u64>() {
        return (seconds > 0).then_some(seconds);
    }
    let reference = httpdate::parse_http_date(headers.get("Date")?.to_str().ok()?).ok()?;
    parse_retry_after(value, reference)
}

pub fn parse_hosted_search_json(
    kind: HostedSearchKind,
    body: &str,
    limit: usize,
) -> Result<Vec<SearchResultItem>, SearchError> {
    let provider = kind.id();
    let malformed = || {
        SearchError::malformed_or_unrecognized(
            provider,
            "Expected search results with valid titles, URLs and snippets",
        )
    };
    if body.trim_start().starts_with('<') && super::scraper::is_challenge_html(body) {
        return Err(SearchError::challenge(
            provider,
            "The search service returned an anti-bot challenge",
        ));
    }
    let value: serde_json::Value = serde_json::from_str(body).map_err(|_| malformed())?;
    let obj = value.as_object().ok_or_else(malformed)?;
    let array = obj.get("results").and_then(serde_json::Value::as_array);
    if let Some(error) = check_json_error_payload(provider, obj, array.is_some()) {
        return Err(error);
    }
    let array = array.ok_or_else(malformed)?;
    let mut result = Vec::new();
    for item in array.iter().take(limit) {
        let item = item.as_object().ok_or_else(malformed)?;
        let title = item
            .get("title")
            .and_then(serde_json::Value::as_str)
            .filter(|v| !v.trim().is_empty())
            .ok_or_else(malformed)?;
        let url = item
            .get("url")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(malformed)?;
        let parsed = reqwest::Url::parse(url).map_err(|_| malformed())?;
        if !matches!(parsed.scheme(), "http" | "https")
            || parsed.host_str().is_none()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err(malformed());
        }
        let snippet = match kind {
            HostedSearchKind::Ollama => item.get("content").and_then(serde_json::Value::as_str),
            HostedSearchKind::Keenable => item
                .get("snippet")
                .and_then(serde_json::Value::as_str)
                .filter(|s| !s.is_empty())
                .or_else(|| item.get("description").and_then(serde_json::Value::as_str)),
        }
        .ok_or_else(malformed)?;
        result.push(SearchResultItem {
            title: title.into(),
            url: url.into(),
            snippet: snippet.into(),
            score: 1.0 / (result.len() + 1) as f32,
        });
    }
    Ok(result)
}

#[async_trait]
impl SearchProvider for HostedSearchProvider {
    async fn search(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchResultItem>, SearchError> {
        let provider = self.kind.id();
        let key = self.api_key.as_deref().filter(|v| !v.trim().is_empty());
        if self.kind == HostedSearchKind::Ollama && key.is_none() {
            return Err(SearchError::auth_or_config(
                provider,
                "An Ollama account API key is required for hosted search",
            ));
        }
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|e| classify_reqwest_error(provider, "Building search client", e))?;
        let limit = limit.clamp(1, 10);
        let mut request = client
            .post(&self.endpoint_url)
            .header("Accept", "application/json")
            .json(&serde_json::json!({"query":query,"max_results":limit}));
        request = match self.kind {
            HostedSearchKind::Keenable => request.header("X-Keenable-Title", "Sthira"),
            HostedSearchKind::Ollama => request.bearer_auth(key.unwrap_or_default()),
        };
        let mut response = request
            .send()
            .await
            .map_err(|e| classify_reqwest_error(provider, "Hosted search request", e))?;
        let status = response.status();
        let retry_after_seconds = parse_retry_after_headers(response.headers());
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(
                SearchError::rate_limited(provider, "HTTP 429 Too Many Requests")
                    .with_retry_after(retry_after_seconds),
            );
        }
        if matches!(status.as_u16(), 400..=402) {
            return Err(SearchError::auth_or_config(
                provider,
                format!(
                    "Search access/configuration rejected (HTTP {})",
                    status.as_u16()
                ),
            ));
        }
        if !status.is_success() && status != reqwest::StatusCode::FORBIDDEN {
            return Err(SearchError::provider_http(
                provider,
                status.as_u16(),
                format!("HTTP {}", status.as_u16()),
            ));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| classify_reqwest_error(provider, "Reading hosted search response", e))?
        {
            if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
                return Err(SearchError::malformed_or_unrecognized(
                    provider,
                    "Search response exceeds the supported size",
                ));
            }
            bytes.extend_from_slice(&chunk);
        }
        let body = std::str::from_utf8(&bytes).map_err(|_| {
            SearchError::malformed_or_unrecognized(provider, "Search response is not UTF-8")
        })?;
        if status == reqwest::StatusCode::FORBIDDEN {
            if body.trim_start().starts_with('<') && super::scraper::is_challenge_html(body) {
                return Err(SearchError::challenge(
                    provider,
                    "The search service returned an anti-bot challenge",
                ));
            }
            return Err(SearchError::auth_or_config(
                provider,
                "Search access/configuration rejected (HTTP 403)",
            ));
        }
        parse_hosted_search_json(self.kind, body, limit).map_err(|mut error| {
            if error.kind == super::SearchErrorKind::RateLimited {
                error = error.with_retry_after(retry_after_seconds);
            }
            error.message = crate::credentials::redact_key(error.message, key)
                .chars()
                .take(400)
                .collect();
            error
        })
    }
}
