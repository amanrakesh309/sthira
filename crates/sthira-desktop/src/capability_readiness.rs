//! Explicit source-free development probes. No workflow, page, permission or default writes.
use crate::AppState;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;
use sthira_core::{
    llm::{streaming::ProgressiveStreamChunk, CancellationToken},
    Engine,
};
use tauri::State;
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Generation,
    AgentActions,
}
#[derive(Debug, Serialize)]
pub struct CapabilityCheck {
    pub model_id: String,
    pub model_name: String,
    pub provider_name: String,
    pub message: String,
}
fn enabled(debug: bool, beta: bool, flag: Option<&str>) -> bool {
    debug && !beta && flag == Some("1")
}
fn require() -> Result<(), String> {
    if enabled(
        cfg!(debug_assertions),
        crate::release_profile::PUBLIC_BETA,
        std::env::var("STHIRA_DEV_CAPABILITY_SETUP").ok().as_deref(),
    ) {
        Ok(())
    } else {
        Err("Capability checks require an explicitly enabled development desktop session.".into())
    }
}
fn selection(
    engine: &Engine,
    id: &str,
) -> Result<
    (
        sthira_core::models::router::ProviderModelEntry,
        sthira_core::models::router::ProviderEntry,
        Option<String>,
    ),
    String,
> {
    let reader = engine.db().reader().map_err(|e| e.to_string())?;
    let entry = sthira_core::db::providers_repo::get_model_entry(&reader, id)
        .map_err(|e| e.to_string())?
        .ok_or("The selected model is no longer configured.")?;
    if !entry.0.is_enabled || !entry.1.is_enabled {
        return Err("The selected model or connection is disabled.".into());
    }
    Ok(entry)
}
async fn bounded<T>(
    future: impl std::future::Future<Output = Result<T, String>>,
    token: &CancellationToken,
    limit: Duration,
) -> Result<T, String> {
    tokio::select! {biased;_=token.wait_for_cancellation()=>Err("Stopped. No workspace action was performed.".into()),result=tokio::time::timeout(limit,future)=>result.unwrap_or_else(|_|Err("The capability check timed out. Check the service and retry explicitly.".into()))}
}
async fn text_probe(engine: &Engine, id: &str) -> Result<(), String> {
    let (tx, mut rx) = tokio::sync::mpsc::channel(32);
    let producer=sthira_core::engines::streaming_engine::execute_adaptive_stream(engine,"Source-free connection test. Reply with one short sentence: Sthira generation check ready. Do not use tools or describe workspace data.",sthira_core::OperationalMode::Act,Some(id.into()),tx);
    let collector = async move {
        let (mut length, mut complete) = (0usize, false);
        while let Some(chunk) = rx.recv().await {
            match chunk {
                ProgressiveStreamChunk::TextToken(t) => {
                    length += t.trim().len();
                    if length > 8192 {
                        return Err("The generation check exceeded its response limit.".into());
                    }
                }
                ProgressiveStreamChunk::Complete { .. } => complete = true,
                _ => {}
            }
        }
        if !complete || length == 0 {
            Err("The generation check returned no completed text.".into())
        } else {
            Ok(())
        }
    };
    tokio::try_join!(producer, collector)?;
    Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FinishProbe {
    #[serde(rename = "type")]
    kind: String,
    summary: String,
    handoff: String,
}
pub async fn check_model(
    engine: &Engine,
    capability: Capability,
    id: &str,
    token: &CancellationToken,
) -> Result<CapabilityCheck, String> {
    if token.is_cancelled() {
        return Err("Stopped. No workspace action was performed.".into());
    }
    let entry = selection(engine, id)?;
    let signature = serde_json::to_value(&entry).map_err(|e| e.to_string())?;
    let work = async {
        match capability {
            Capability::Generation => text_probe(engine, id).await?,
            Capability::AgentActions => {
                let resolved = {
                    let reader = engine.db().reader().map_err(|e| e.to_string())?;
                    sthira_core::llm::resolve_model_provider(
                        &reader,
                        Some(id),
                        engine.model(),
                        engine.credentials(),
                    )
                    .map_err(|e| e.to_string())?
                };
                let schema = json!({"type":"object","additionalProperties":false,"properties":{"type":{"type":"string","enum":["finish"]},"summary":{"type":"string","minLength":1,"maxLength":500},"handoff":{"type":"string","minLength":1,"maxLength":500}},"required":["type","summary","handoff"]});
                let raw=resolved.provider.generate_json(&schema,"This is a source-free structured-response compatibility check. You have no tools and no workspace context. Return only the requested finish JSON.","Return type finish, summary Synthetic capability check., and handoff No workspace action performed.").await.map_err(|_|"The structured-response request failed. Check this model and connection; text generation is tested separately.".to_string())?;
                let value:FinishProbe=serde_json::from_str(&raw).map_err(|_|"The model did not return the required structured action. Text generation is tested separately.".to_string())?;
                if value.kind != "finish"
                    || [&value.summary, &value.handoff]
                        .iter()
                        .any(|s| s.trim().is_empty() || s.chars().count() > 500)
                {
                    return Err("The model did not return a complete structured finish action. Text generation is tested separately.".into());
                }
            }
        }
        if serde_json::to_value(selection(engine, id)?).map_err(|e| e.to_string())? != signature {
            return Err(
                "Model configuration changed during the check. Test the current selection again."
                    .into(),
            );
        }
        Ok(CapabilityCheck{model_id:id.into(),model_name:entry.0.display_name,provider_name:entry.1.display_name,message:match capability{Capability::Generation=>"Completed text response received. This does not verify answer quality or Agent actions.",Capability::AgentActions=>"Structured finish response passed. No tools were called; this does not certify multi-step Agent quality."}.into()})
    };
    bounded(work, token, Duration::from_secs(60)).await
}
fn request_valid(id: &str) -> Result<(), String> {
    if id.starts_with("capability-check:") && id.len() <= 100 {
        Ok(())
    } else {
        Err("Invalid capability check identity.".into())
    }
}
#[tauri::command]
pub async fn cmd_check_model_capability(
    state: State<'_, AppState>,
    model_id: String,
    capability: Capability,
    request_id: String,
) -> Result<CapabilityCheck, String> {
    require()?;
    request_valid(&request_id)?;
    let token = state
        .requests
        .register_unique(&request_id)
        .ok_or("This capability check is already running.")?;
    let result = check_model(&state.engine, capability, &model_id, &token).await;
    state.requests.unregister(&request_id);
    result
}
#[tauri::command]
pub async fn cmd_check_embedding_capability(
    state: State<'_, AppState>,
    request_id: String,
) -> Result<serde_json::Value, String> {
    require()?;
    request_valid(&request_id)?;
    let token = state
        .requests
        .register_unique(&request_id)
        .ok_or("This capability check is already running.")?;
    let result = bounded(
        crate::semantic_retrieval::check_configured_embeddings(&state.engine),
        &token,
        Duration::from_secs(60),
    )
    .await;
    state.requests.unregister(&request_id);
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_are_hidden_and_rejected_outside_explicit_development() {
        for debug in [false, true] {
            for beta in [false, true] {
                for flag in [None, Some("0"), Some("1")] {
                    assert_eq!(
                        enabled(debug, beta, flag),
                        debug && !beta && flag == Some("1")
                    );
                }
            }
        }
    }
    #[tokio::test]
    async fn stop_and_timeout_do_not_leave_a_background_probe() {
        let token = CancellationToken::new();
        let stop = token.clone();
        let job = async move {
            tokio::time::sleep(Duration::from_millis(5)).await;
            stop.cancel();
        };
        let (result, _) = tokio::join!(
            bounded(
                std::future::pending::<Result<(), String>>(),
                &token,
                Duration::from_secs(5)
            ),
            job
        );
        assert!(result.unwrap_err().contains("Stopped"));
        assert!(bounded(
            std::future::pending::<Result<(), String>>(),
            &CancellationToken::new(),
            Duration::from_millis(5)
        )
        .await
        .unwrap_err()
        .contains("timed out"));
    }
}
