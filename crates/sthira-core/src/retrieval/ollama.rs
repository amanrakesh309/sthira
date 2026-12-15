//! Strict local embeddings. Deliberately does not reuse legacy synthetic fallbacks.
use super::index::EmbeddingBackend;
use super::{digest, invalid, EmbeddingSpace};
use crate::CoreError;
use async_trait::async_trait;
use serde_json::{json, Value};
use std::time::Duration;
pub struct LocalOllamaEmbeddings {
    provider: String,
    model: String,
    base: String,
    dimensions: usize,
    client: reqwest::Client,
}
impl LocalOllamaEmbeddings {
    pub fn new(
        provider: &str,
        model: &str,
        base: &str,
        dimensions: usize,
    ) -> Result<Self, CoreError> {
        EmbeddingSpace::new(provider, model, "configuration-validation", dimensions)?;
        let url =
            reqwest::Url::parse(base).map_err(|_| invalid("Invalid embedding service address."))?;
        if url.scheme() != "http"
            || !matches!(
                url.host_str(),
                Some("localhost" | "127.0.0.1" | "[::1]" | "::1")
            )
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || !matches!(url.path(), "" | "/" | "/api" | "/api/")
        {
            return Err(invalid("Development embeddings require an explicit local Ollama HTTP service without credentials or URL parameters."));
        }
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| invalid("Could not initialize the embedding service."))?;
        Ok(Self {
            provider: provider.into(),
            model: model.into(),
            base: base.trim_end_matches('/').trim_end_matches("/api").into(),
            dimensions,
            client,
        })
    }
    async fn json(&self, mut response: reqwest::Response) -> Result<Value, CoreError> {
        if !response.status().is_success() {
            return Err(invalid(&format!("Embedding service returned HTTP {}. Check the configured embedding model and service.",response.status().as_u16())));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| invalid("Embedding service response was interrupted."))?
        {
            if bytes.len() + chunk.len() > 8 * 1024 * 1024 {
                return Err(invalid("Embedding service response exceeded 8 MiB."));
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes)
            .map_err(|_| invalid("Embedding service returned invalid JSON."))
    }
}
#[async_trait]
impl EmbeddingBackend for LocalOllamaEmbeddings {
    async fn space(&self) -> Result<EmbeddingSpace, CoreError> {
        let response=self.client.get(format!("{}/api/tags",self.base)).send().await.map_err(|_|invalid("The configured embedding service is unavailable. Keyword search is still available."))?;
        let tags = self.json(response).await?;
        let model=tags["models"].as_array().and_then(|models|models.iter().find(|m|m["name"].as_str()==Some(&self.model)||m["model"].as_str()==Some(&self.model))).ok_or_else(||invalid("The configured embedding model is not installed in this service. No model was downloaded."))?;
        let revision=model["digest"].as_str().filter(|d|d.len()==64&&d.bytes().all(|b|b.is_ascii_hexdigit())).ok_or_else(||invalid("Embedding service did not provide a verifiable model digest. Semantic matching is unavailable."))?;
        let fingerprint = digest(&[self.base.as_bytes(), revision.as_bytes()]);
        EmbeddingSpace::new(&self.provider, &self.model, &fingerprint, self.dimensions)
    }
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        if texts.is_empty() || texts.len() > 16 || texts.iter().any(|s| s.len() > 16384) {
            return Err(invalid("Embedding batches require 1–16 bounded passages."));
        }
        let response = self
            .client
            .post(format!("{}/api/embed", self.base))
            .json(&json!({"model":self.model,"input":texts,"truncate":false}))
            .send()
            .await
            .map_err(|_| {
                invalid(
                    "The configured embedding service is unavailable. Retry when it is running.",
                )
            })?;
        let value = self.json(response).await?;
        let vectors = value["embeddings"]
            .as_array()
            .filter(|v| v.len() == texts.len())
            .ok_or_else(|| invalid("Embedding service returned an invalid vector count."))?;
        vectors.iter().map(|v|{
            let values=v.as_array().filter(|v|v.len()==self.dimensions).ok_or_else(||invalid("Embedding dimensions differ from the configured model. Reconfigure and rebuild."))?;
            values.iter().map(|v|{let n=v.as_f64().ok_or_else(||invalid("Embedding service returned a nonnumeric value."))? as f32;if !n.is_finite(){return Err(invalid("Embedding service returned a non-finite value."));}Ok(n)}).collect()
        }).collect()
    }
}
