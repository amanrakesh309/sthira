//! Explicit source-free gateway wire diagnostics; no Engine, pages or credential writes.
use serde_json::json;
use std::{path::PathBuf, time::Duration};
use sthira_core::credentials::PlatformCredentialStore;

#[path = "../../sthira-core/tests/support/saved_connection.rs"]
mod saved_connection;

#[path = "support/gateway_diagnostic.rs"]
mod gateway_diagnostic;
use gateway_diagnostic::{diagnostic_summary, probe_bytes, safe_tag};

#[tokio::test]
#[ignore = "Explicit source-free live diagnostic; requires saved selectors, opt-in and a new empty output directory"]
async fn configured_gateway_plain_and_structured_source_free_probes() {
    assert_eq!(
        std::env::var("STHIRA_LIVE_GATEWAY_DIAGNOSTIC").as_deref(),
        Ok("1")
    );
    let output = PathBuf::from(
        std::env::var_os("STHIRA_LIVE_GATEWAY_DIAGNOSTIC_DIR")
            .expect("Explicit new diagnostic output directory required"),
    );
    assert!(output.is_absolute());
    if output.exists() {
        assert!(
            output.is_dir() && std::fs::read_dir(&output).unwrap().next().is_none(),
            "Refusing nonempty diagnostic output directory"
        );
    } else {
        std::fs::create_dir(&output).unwrap();
    }
    let selected =
        std::env::var("STHIRA_LIVE_SETTINGS_MODEL").expect("Select the exact saved model row");
    let database = PathBuf::from(
        std::env::var_os("STHIRA_LIVE_SETTINGS_DB")
            .expect("Explicit saved Settings database required"),
    );
    let (provider, key) =
        saved_connection::configured_connection(&database, &selected, &PlatformCredentialStore);
    assert_eq!(provider.provider_type, "openai_compatible");
    let model = &provider.models[0].model_identifier;
    let url = format!(
        "{}/chat/completions",
        provider.base_url.trim_end_matches('/')
    );
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(45))
        .build()
        .unwrap();
    let schema = json!({"type":"object","additionalProperties":false,"properties":{"ok":{"type":"boolean"}},"required":["ok"]});
    let structured_system = format!("This is a source-free connection diagnostic. You have no tools or workspace context.\n\nYou MUST respond ONLY with valid JSON conforming to this schema:\n{schema}");
    let plain = json!({"model":model,"messages":[{"role":"system","content":"This is a source-free connection diagnostic. You have no tools or workspace context."},{"role":"user","content":"Reply exactly READY."}],"temperature":0,"max_tokens":8192,"stream":false});
    let structured = json!({"model":model,"messages":[{"role":"system","content":structured_system},{"role":"user","content":"Return {\"ok\":true}."}],"response_format":{"type":"json_schema","json_schema":{"name":"sthira_response","strict":false,"schema":schema}},"chat_template_kwargs":{"enable_thinking":false},"temperature":0,"max_tokens":8192,"stream":false});
    let mut report = json!({"layer":"Source-free live gateway HTTP diagnostic; not Research, Agent quality or native GUI acceptance.","saved_model_row_id":safe_tag(Some(&json!(selected)),key.as_deref()),"requested_model":safe_tag(Some(&json!(model)),key.as_deref()),"retention":"Allowlisted response metadata only; no raw response body, prompt, request headers or credential retained.","probes":[]});
    for (name, payload) in [("plain", plain), ("structured", structured)] {
        let mut result = probe_bytes(
            &client,
            &url,
            &serde_json::to_vec(&payload).unwrap(),
            key.as_deref(),
            Duration::from_secs(45),
        )
        .await;
        result["probe"] = json!(name);
        report["probes"].as_array_mut().unwrap().push(result);
        std::fs::write(
            output.join("report.json"),
            serde_json::to_vec_pretty(&report).unwrap(),
        )
        .unwrap();
    }
    println!(
        "Source-free diagnostic metadata: {}",
        output.join("report.json").display()
    );
}

#[test]
fn diagnostic_shape_distinguishes_array_content_without_retaining_private_text() {
    let body = json!({
        "model":"gemini-reported",
        "choices":[{"message":{"content":[{"type":"text","text":"READY"}],"reasoning_content":"PRIVATE_REASONING_SENTINEL","refusal":null},"finish_reason":"length"}],
        "usage":{"prompt_tokens":3,"completion_tokens":8192,"total_tokens":8195},
        "api_key":"PRIVATE_KEY_SENTINEL",
        "authorization":"PRIVATE_AUTH_SENTINEL",
        "error":{"message":"PRIVATE_ERROR_SENTINEL","code":"route_error","type":"gateway_error"}
    });
    let result = diagnostic_summary(&body, Some("PRIVATE_KEY_SENTINEL"));
    assert_eq!(result["choices"][0]["content"]["type"], "array");
    assert_eq!(result["choices"][0]["content"]["parts"][0]["text_chars"], 5);
    assert_eq!(result["choices"][0]["adapter_string_content"], false);
    assert_eq!(result["choices"][0]["plain_ready"], true);
    assert_eq!(result["choices"][0]["finish_reason"], "length");
    assert_eq!(result["usage"]["completion_tokens"], 8192);
    assert_eq!(result["model"], "gemini-reported");
    assert!(!result.to_string().contains("PRIVATE_"));
    assert!(!result.to_string().contains("\"READY\""));
}

#[test]
fn diagnostic_summary_redacts_the_exact_secret_and_checks_tiny_json() {
    let body = json!({
        "model":"route-EXACT_SECRET",
        "choices":[{"message":{"content":" {\"ok\":true} "},"finish_reason":"stop"}],
        "error":{"code":"EXACT_SECRET","type":"upstream_error","message":"EXACT_SECRET"},
        "credentials":{"token":"ANOTHER_PRIVATE_SECRET"}
    });
    let result = diagnostic_summary(&body, Some("EXACT_SECRET"));
    assert_eq!(result["choices"][0]["adapter_string_content"], true);
    assert_eq!(result["choices"][0]["tiny_json_matches"], true);
    assert!(!result.to_string().contains("EXACT_SECRET"));
    assert!(!result.to_string().contains("ANOTHER_PRIVATE_SECRET"));
}

#[test]
fn diagnostic_tags_redact_unrelated_credential_markers_before_truncation() {
    for tag in [
        "Bearer OTHER_SECRET",
        "api_key=OTHER_SECRET",
        "api-key: OTHER_SECRET",
        "access_token=OTHER_SECRET",
        "authorization: OTHER_SECRET",
        "client_secret=OTHER_SECRET",
        "password=OTHER_SECRET",
        "sk-OTHER_SECRET",
        "gsk_OTHER_SECRET",
        "AIzaOTHER_SECRET",
        "ghp_OTHER_SECRET",
        "github_pat_OTHER_SECRET",
        "hf_OTHER_SECRET",
        "xoxb-OTHER_SECRET",
        "eyJheader.eyJpayload.signature",
    ] {
        assert_eq!(
            safe_tag(Some(&json!(tag)), Some("DIFFERENT_SELECTED_SECRET")),
            "[REDACTED]",
            "Credential-like tags must not enter diagnostic output"
        );
    }
}
