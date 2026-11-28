use serde_json::Value;
use std::collections::BTreeSet;

fn config() -> Value {
    serde_json::from_str(include_str!("../tauri.conf.json")).unwrap()
}

fn sources<'a>(policy: &'a Value, directive: &str) -> BTreeSet<&'a str> {
    policy[directive]
        .as_str()
        .unwrap_or_else(|| panic!("Missing CSP directive: {directive}"))
        .split_whitespace()
        .collect()
}

#[test]
fn production_webview_denies_remote_or_inline_executable_content() {
    let config = config();
    let _: tauri::Config = serde_json::from_value(config.clone()).unwrap();
    let policy = &config["app"]["security"]["csp"];
    assert_eq!(sources(policy, "default-src"), BTreeSet::from(["'none'"]));
    assert_eq!(sources(policy, "script-src"), BTreeSet::from(["'self'"]));
    for directive in ["frame-src", "object-src", "base-uri", "form-action"] {
        assert_eq!(sources(policy, directive), BTreeSet::from(["'none'"]));
    }
    // Leave Tauri's automatic asset nonce/hash injection enabled.
    assert!(matches!(
        config["app"]["security"]["dangerousDisableAssetCspModification"],
        Value::Null | Value::Bool(false)
    ));
}

#[test]
fn production_network_access_is_limited_to_native_ipc_and_supported_images() {
    let config = config();
    let policy = &config["app"]["security"]["csp"];
    assert_eq!(
        sources(policy, "connect-src"),
        BTreeSet::from(["'self'", "ipc:", "http://ipc.localhost"])
    );
    let images = sources(policy, "img-src");
    for allowed in ["'self'", "https:", "http:", "data:", "blob:"] {
        assert!(images.contains(allowed));
    }
    assert!(!images.contains("*"));
    assert!(!images.contains("file:"));
    assert!(sources(policy, "style-src").contains("'unsafe-inline'"));
}

#[test]
fn development_hmr_exceptions_do_not_leak_into_production() {
    let config = config();
    let security = &config["app"]["security"];
    assert!(sources(&security["devCsp"], "script-src").contains("'unsafe-inline'"));
    assert!(!sources(&security["csp"], "script-src").contains("'unsafe-inline'"));
    for endpoint in ["ws://localhost:1420", "ws://127.0.0.1:1420"] {
        assert!(sources(&security["devCsp"], "connect-src").contains(endpoint));
        assert!(!sources(&security["csp"], "connect-src").contains(endpoint));
    }
}

#[test]
fn beta_overlay_enables_only_the_initial_package_and_preserves_security() {
    let base = config();
    let beta: Value = serde_json::from_str(include_str!("../tauri.beta.conf.json")).unwrap();
    assert!(beta.get("app").is_none());
    let mut merged = base;
    merged["bundle"] = beta["bundle"].clone();
    let _: tauri::Config = serde_json::from_value(merged.clone()).unwrap();
    assert_eq!(merged["bundle"]["active"], true);
    assert_eq!(merged["bundle"]["targets"], serde_json::json!(["deb"]));
    for icon in merged["bundle"]["icon"].as_array().unwrap() {
        assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(icon.as_str().unwrap())
            .is_file());
    }
}
