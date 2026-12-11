//! Controlled loopback wire contracts; no live model or owner configuration.
use serde_json::{json, Value};
use sthira_core::{llm::OpenAiCompatibleProvider, Locality, ModelProvider};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn emitted_requests(schema: &Value, fallback: bool) -> Vec<String> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let mut requests = Vec::new();
        for index in 0..if fallback { 2 } else { 1 } {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = Vec::new();
            let mut buffer = [0; 4096];
            let (end, length) = loop {
                let count = socket.read(&mut buffer).await.unwrap();
                assert_ne!(count, 0);
                bytes.extend_from_slice(&buffer[..count]);
                if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&bytes[..end]);
                    assert!(headers.starts_with("POST /v1/chat/completions "));
                    let length = headers
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|value| value.trim().parse::<usize>().unwrap())
                        })
                        .unwrap();
                    break (end + 4, length);
                }
            };
            while bytes.len() < end + length {
                let count = socket.read(&mut buffer).await.unwrap();
                assert_ne!(count, 0);
                bytes.extend_from_slice(&buffer[..count]);
            }
            requests.push(String::from_utf8(bytes[end..end + length].to_vec()).unwrap());
            let (status, body) = if fallback && index == 0 {
                (
                    "400 Bad Request",
                    json!({"error":"Unsupported response_format json_schema"}).to_string(),
                )
            } else {
                (
                    "200 OK",
                    json!({"choices":[{"message":{"content":"{\"ok\":true}"}}]}).to_string(),
                )
            };
            socket.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
        }
        requests
    });
    let provider = OpenAiCompatibleProvider::with_credentials(
        "explicit-selected-model",
        endpoint,
        "",
        Locality::Local,
    );
    assert_eq!(
        provider
            .generate_json(schema, "No source context", "Return the requested JSON.")
            .await
            .unwrap(),
        r#"{"ok":true}"#
    );
    server.await.unwrap()
}

fn request_body(schema: &Value, structured: bool) -> Value {
    let mut body = json!({
        "model":"explicit-selected-model",
        "messages":[
            {"role":"system","content":format!("No source context\n\nYou MUST respond ONLY with valid JSON conforming to this schema:\n{schema}")},
            {"role":"user","content":"Return the requested JSON."}
        ],
        "response_format":{"type":"json_object"}
    });
    if structured {
        body["response_format"] = json!({"type":"json_schema","json_schema":{"name":"sthira_response","strict":false,"schema":schema}});
        body["chat_template_kwargs"] = json!({"enable_thinking":false});
        body["temperature"] = json!(0);
        body["max_tokens"] = json!(8192);
    }
    body
}

#[derive(serde::Deserialize)]
struct WireRequest {
    response_format: WireResponseFormat,
}
#[derive(serde::Deserialize)]
struct WireResponseFormat {
    json_schema: WireJsonSchema,
}
#[derive(serde::Deserialize)]
struct WireJsonSchema {
    schema: WireActionUnion,
}
#[derive(serde::Deserialize)]
struct WireActionUnion {
    #[serde(rename = "oneOf")]
    variants: Vec<WireVariant>,
}
#[derive(serde::Deserialize)]
struct WireVariant {
    properties: OrderedPropertyNames,
}
struct OrderedPropertyNames(Vec<String>);
impl<'de> serde::Deserialize<'de> for OrderedPropertyNames {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PropertyVisitor;
        impl<'de> serde::de::Visitor<'de> for PropertyVisitor {
            type Value = OrderedPropertyNames;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("properties in their actual HTTP wire order")
            }
            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                mut map: M,
            ) -> Result<Self::Value, M::Error> {
                let mut names = Vec::new();
                while let Some((name, _)) = map.next_entry::<String, serde::de::IgnoredAny>()? {
                    names.push(name);
                }
                Ok(OrderedPropertyNames(names))
            }
        }
        deserializer.deserialize_map(PropertyVisitor)
    }
}
fn agent_schema() -> Value {
    serde_json::to_value(schemars::schema_for!(
        sthira_core::workspace_agent::AgentAction
    ))
    .unwrap()
}
async fn assert_type_first(schema: &Value, fallback: bool) {
    let requests = emitted_requests(schema, fallback).await;
    let body: Value = serde_json::from_str(&requests[0]).unwrap();
    assert_eq!(body, request_body(schema, true), "Schema, messages, constraints, selected model and generation options must remain semantically identical");
    let wire: WireRequest = serde_json::from_str(&requests[0]).unwrap();
    assert!(!wire.response_format.json_schema.schema.variants.is_empty());
    for variant in wire.response_format.json_schema.schema.variants {
        assert_eq!(
            variant.properties.0.first().map(String::as_str),
            Some("type"),
            "Every local Agent branch must emit the tag before its optional/action-specific fields"
        );
    }
    if fallback {
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[1], serde_json::to_string(&request_body(schema, false)).unwrap(), "Explicit unsupported-schema fallback retains the exact legacy JSON-object wire body also used by remote providers");
    }
}

#[tokio::test]
async fn local_openai_agent_schema_is_discriminator_first_without_other_wire_changes() {
    assert_type_first(&agent_schema(), false).await;
}

#[tokio::test]
async fn local_openai_narrowed_and_single_variant_schemas_keep_every_constraint() {
    let mut schema = agent_schema();
    schema["oneOf"].as_array_mut().unwrap().retain(|variant| {
        !variant["properties"]["type"]["enum"][0]
            .as_str()
            .unwrap()
            .starts_with("propose_")
    });
    assert_type_first(&schema, false).await;
    schema["oneOf"]
        .as_array_mut()
        .unwrap()
        .retain(|variant| variant["properties"]["type"]["enum"][0] == "finish");
    assert_eq!(schema["oneOf"].as_array().unwrap().len(), 1);
    assert_type_first(&schema, false).await;
    let tag = schema["oneOf"][0]["properties"]["type"]
        .as_object_mut()
        .unwrap();
    tag.remove("enum");
    tag.insert("const".into(), json!("finish"));
    assert_type_first(&schema, false).await;
}

#[tokio::test]
async fn local_openai_research_and_malformed_action_schemas_keep_exact_wire_format() {
    let research = json!({"title":"GroundedExtractionOutput","type":"object","properties":{"findings":{"type":"array","items":{"type":"object","properties":{"exact_quote":{"type":"string"},"statement":{"type":"string"}},"required":["exact_quote","statement"]}}},"required":["findings"]});
    let mut unrelated = agent_schema();
    unrelated["title"] = json!("UnrelatedAction");
    let mut malformed = agent_schema();
    malformed["oneOf"][0]["additionalProperties"] = json!(true);
    for schema in [research, unrelated, malformed] {
        let requests = emitted_requests(&schema, false).await;
        assert_eq!(
            requests[0],
            serde_json::to_string(&request_body(&schema, true)).unwrap(),
            "Non-action or malformed schemas must retain the exact existing request serialization"
        );
    }
}

#[tokio::test]
async fn local_openai_agent_schema_unsupported_fallback_preserves_legacy_json_object_wire() {
    assert_type_first(&agent_schema(), true).await;
}
