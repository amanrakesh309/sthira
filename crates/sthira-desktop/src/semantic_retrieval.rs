//! Development-only personal retrieval. No implicit model selection or installation.
use crate::AppState;
use std::sync::Arc;
use sthira_core::{
    retrieval::{
        index::{self, IndexStatus, RetrievalResult},
        ollama::LocalOllamaEmbeddings,
    },
    Engine,
};
use tauri::State;
fn allowed(debug: bool, beta: bool, flag: Option<&str>) -> bool {
    debug && !beta && flag == Some("1")
}
pub fn development_enabled() -> bool {
    allowed(
        cfg!(debug_assertions),
        crate::release_profile::PUBLIC_BETA,
        std::env::var("STHIRA_DEV_RETRIEVAL").ok().as_deref(),
    )
}
fn require() -> Result<(), String> {
    if development_enabled() {
        Ok(())
    } else {
        Err(
            "Semantic retrieval is available only in explicitly enabled development sessions."
                .into(),
        )
    }
}
pub fn configure(engine: &Engine) -> Result<Engine, String> {
    require()?;
    let id = std::env::var("STHIRA_EMBED_MODEL_ID")
        .map_err(|_| "No embedding model configured for this development session.")?;
    let dimensions = std::env::var("STHIRA_EMBED_DIMENSIONS")
        .ok()
        .and_then(|n| n.parse::<usize>().ok())
        .ok_or("Embedding dimensions have not been configured.")?;
    configure_selected(engine, &id, dimensions)
}

/// Explicit adapter binding used by native startup and isolated handler checks.
pub fn configure_selected(engine: &Engine, id: &str, dimensions: usize) -> Result<Engine, String> {
    Ok(engine.with_retrieval(Arc::new(selected_backend(engine, id, dimensions)?)))
}
fn selected_backend(
    engine: &Engine,
    id: &str,
    dimensions: usize,
) -> Result<CatalogEmbeddings, String> {
    let reader = engine.db().reader().map_err(|e| e.to_string())?;
    let (model, provider, key) = sthira_core::db::providers_repo::get_model_entry(&reader, id)
        .map_err(|e| e.to_string())?
        .ok_or("The configured embedding model is unavailable.")?;
    if !model.is_enabled
        || !provider.is_enabled
        || provider.provider_type != "ollama"
        || key.is_some_and(|k| !k.is_empty())
    {
        return Err("This development path needs an enabled local Ollama embedding model without authentication. Generation compatibility does not establish embedding support.".into());
    }
    let backend = LocalOllamaEmbeddings::new(
        &provider.id,
        &model.model_identifier,
        &provider.base_url,
        dimensions,
    )
    .map_err(|e| e.to_string())?;
    let backend = CatalogEmbeddings {
        db: engine.db().clone(),
        model_id: model.id,
        provider_id: provider.id,
        model_identifier: model.model_identifier,
        base_url: provider.base_url,
        inner: backend,
    };
    Ok(backend)
}
/// Tests only fixed synthetic strings, never saved pages or derived index state.
pub async fn check_configured_embeddings(engine: &Engine) -> Result<serde_json::Value, String> {
    use sthira_core::retrieval::index::EmbeddingBackend;
    require()?;
    let id=std::env::var("STHIRA_EMBED_MODEL_ID").map_err(|_|"No development embedding model configured. Generation model selection does not configure embeddings.")?;
    let dimensions = std::env::var("STHIRA_EMBED_DIMENSIONS")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .ok_or("Embedding dimensions are not configured.")?;
    let backend = selected_backend(engine, &id, dimensions)?;
    let space = backend.space().await.map_err(|e| e.to_string())?;
    let vectors = backend
        .embed(&[
            "A small garden grows herbs.".into(),
            "A journal recovers committed records.".into(),
        ])
        .await
        .map_err(|e| e.to_string())?;
    if vectors.len() != 2 {
        return Err("Embedding service returned an invalid vector count.".into());
    }
    for vector in vectors {
        sthira_core::retrieval::Vector::new(&space, vector).map_err(|e| e.to_string())?;
    }
    if backend.space().await.map_err(|e| e.to_string())? != space {
        return Err("Embedding configuration changed during the check. Retry explicitly.".into());
    }
    Ok(
        serde_json::json!({"model_id":id,"model_name":backend.model_identifier,"dimensions":dimensions,"message":format!("Two valid {dimensions}-dimension vectors received. Model identity checked; relevance needs separate source tests. No pages indexed.")}),
    )
}

struct CatalogEmbeddings {
    db: sthira_core::db::Db,
    model_id: String,
    provider_id: String,
    model_identifier: String,
    base_url: String,
    inner: LocalOllamaEmbeddings,
}
impl CatalogEmbeddings {
    fn check(&self) -> Result<(), sthira_core::CoreError> {
        use sthira_core::CoreError;
        let r = self.db.reader()?;
        let entry = sthira_core::db::providers_repo::get_model_entry(&r, &self.model_id)?
            .ok_or_else(|| {
                CoreError::Model(
                    "The embedding model is no longer configured. Keyword search stays available."
                        .into(),
                )
            })?;
        let (model, provider, key) = entry;
        if !model.is_enabled || !provider.is_enabled {
            return Err(CoreError::Model("The selected embedding model or service is disabled. Keyword search stays available.".into()));
        }
        if model.id != self.model_id
            || model.model_identifier != self.model_identifier
            || provider.id != self.provider_id
            || provider.base_url != self.base_url
            || provider.provider_type != "ollama"
            || key.is_some_and(|k| !k.is_empty())
        {
            return Err(CoreError::Model("Embedding configuration changed. Restart the development session and rebuild before using this configuration.".into()));
        }
        Ok(())
    }
}
#[async_trait::async_trait]
impl index::EmbeddingBackend for CatalogEmbeddings {
    async fn space(
        &self,
    ) -> Result<sthira_core::retrieval::EmbeddingSpace, sthira_core::CoreError> {
        self.check()?;
        let value = self.inner.space().await?;
        self.check()?;
        Ok(value)
    }
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, sthira_core::CoreError> {
        self.check()?;
        let value = self.inner.embed(texts).await?;
        self.check()?;
        Ok(value)
    }
}
pub fn status(engine: &Engine) -> Result<IndexStatus, String> {
    let mut status = index::index_status(engine).map_err(|e| e.to_string())?;
    if !status.enabled {
        if let Err(error) = configure(engine) {
            status.message = format!("{error} Keyword Find stays available without AI.");
        }
    }
    Ok(status)
}
#[tauri::command]
pub fn cmd_semantic_index_status(state: State<'_, AppState>) -> Result<IndexStatus, String> {
    require()?;
    status(&state.engine)
}
#[tauri::command]
pub async fn cmd_rebuild_semantic_index(state: State<'_, AppState>) -> Result<IndexStatus, String> {
    require()?;
    let state = state.inner().clone();
    let token = state
        .requests
        .register_unique("retrieval:index")
        .ok_or("An index rebuild is already running.")?;
    tokio::spawn(async move {
        let result = index::rebuild_index(&state.engine, &token).await;
        let result = if token.is_cancelled() {
            index::index_status(&state.engine)
        } else {
            result
        }
        .map_err(|e| index::user_error(&e));
        state.requests.unregister("retrieval:index");
        result
    })
    .await
    .map_err(|_| "Index worker interrupted. Reopen the app and retry.".to_string())?
}
#[tauri::command]
pub fn cmd_stop_semantic_index(state: State<'_, AppState>) -> Result<bool, String> {
    require()?;
    Ok(state.requests.cancel("retrieval:index"))
}
#[tauri::command]
pub async fn cmd_find_semantic(
    state: State<'_, AppState>,
    query: String,
    request_id: String,
) -> Result<RetrievalResult, String> {
    require()?;
    if !request_id.starts_with("retrieval:query:") || request_id.len() > 100 {
        return Err("Invalid retrieval request identity.".into());
    }
    let token = state
        .requests
        .register_unique(&request_id)
        .ok_or("This retrieval is already running.")?;
    let result = tokio::select! {biased;_=token.wait_for_cancellation()=>Err("Meaning search cancelled. Your search text is unchanged.".into()),r=index::retrieve(&state.engine,&query,None,None,15)=>r.map_err(|e|e.to_string())};
    state.requests.unregister(&request_id);
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn explicit_flag_never_enables_release_or_public_beta_retrieval() {
        for debug in [false, true] {
            for beta in [false, true] {
                for flag in [None, Some("0"), Some("1")] {
                    assert_eq!(
                        super::allowed(debug, beta, flag),
                        debug && !beta && flag == Some("1")
                    );
                }
            }
        }
    }
}
