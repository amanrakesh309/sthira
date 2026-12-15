//! Controlled HTTP adapter contracts; no live model or owner configuration.
use serde_json::{json, Value};
use sthira_core::{
    epistemic::extractor::{ExtractionOutput, RawExtractedNode},
    llm::OllamaProvider,
    Locality, ModelProvider,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

// Research's producers are private. These types mirror their serialized fields
// and derive the same schema titles, which previously collided with ExtractionOutput.
#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
struct KeywordExtractionOutput {
    queries: Vec<String>,
}
#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
struct GroundedQuoteItem {
    statement: String,
    exact_quote: String,
}
#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
struct GroundedExtractionOutput {
    findings: Vec<GroundedQuoteItem>,
}

async fn emitted_request(schema: &Value, response: &str) -> Value {
    emitted_request_with_wire(schema, response).await.0
}

async fn emitted_request_with_wire(schema: &Value, response: &str) -> (Value, String) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let response = response.to_owned();
    let expected_response = response.clone();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut bytes = vec![];
        let mut buf = [0; 4096];
        let (end, length) = loop {
            let n = socket.read(&mut buf).await.unwrap();
            assert_ne!(n, 0);
            bytes.extend_from_slice(&buf[..n]);
            if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                let headers = String::from_utf8_lossy(&bytes[..end]);
                assert!(headers.starts_with("POST /api/generate "));
                let length = headers
                    .lines()
                    .find_map(|line| {
                        line.to_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse::<usize>().unwrap())
                    })
                    .unwrap();
                break (end + 4, length);
            }
        };
        while bytes.len() < end + length {
            let n = socket.read(&mut buf).await.unwrap();
            assert_ne!(n, 0);
            bytes.extend_from_slice(&buf[..n]);
        }
        let body = String::from_utf8(bytes[end..end + length].to_vec()).unwrap();
        let response = json!({"response": response}).to_string();
        socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",response.len()).as_bytes()).await.unwrap();
        body
    });
    let provider = OllamaProvider::with_host("explicit-selected-model", endpoint, Locality::Local);
    assert_eq!(
        provider
            .generate_json(schema, "No source context", "Return the requested JSON.")
            .await
            .unwrap(),
        expected_response
    );
    let wire = server.await.unwrap();
    (serde_json::from_str(&wire).unwrap(), wire)
}

#[tokio::test]
async fn native_json_sends_schema_and_disables_thinking_for_the_selected_model() {
    let schema = json!({"type":"object","properties":{"ok":{"type":"boolean"}},"required":["ok"],"additionalProperties":false});
    let body = emitted_request(&schema, r#"{"ok":true}"#).await;
    assert_eq!(body["format"], schema);
    assert_eq!(body["think"], false);
    assert_eq!(body["model"], "explicit-selected-model");
    assert_eq!(body["stream"], false);
    assert_eq!(body["options"], json!({"temperature":0}));
    assert!(body["system"]
        .as_str()
        .unwrap()
        .contains("No source context"));
    assert_eq!(body["prompt"], "Return the requested JSON.");
}

#[tokio::test]
async fn research_query_planning_does_not_receive_a_conflicting_nodes_example() {
    let schema = serde_json::to_value(schemars::schema_for!(KeywordExtractionOutput)).unwrap();
    let body = emitted_request(&schema, r#"{"queries":["RFC 6585 section 4"]}"#).await;
    assert_eq!(body["format"]["title"], "KeywordExtractionOutput");
    assert_eq!(body["format"], schema);
    let prompt = body["system"].as_str().unwrap();
    assert!(prompt.contains("\"queries\""));
    assert!(
        !prompt.contains("\"nodes\""),
        "Query schema received an unrelated nodes envelope: {prompt}"
    );
}

#[tokio::test]
async fn research_findings_do_not_receive_a_conflicting_nodes_example() {
    let schema = serde_json::to_value(schemars::schema_for!(GroundedExtractionOutput)).unwrap();
    let body = emitted_request(&schema, r#"{"findings":[{"statement":"A client can be rate limited.","exact_quote":"Too Many Requests"}]}"#).await;
    assert_eq!(body["format"]["title"], "GroundedExtractionOutput");
    assert_eq!(body["format"], schema);
    let prompt = body["system"].as_str().unwrap();
    assert!(prompt.contains("\"findings\""));
    assert!(
        !prompt.contains("\"nodes\""),
        "Findings schema received an unrelated nodes envelope: {prompt}"
    );
}

#[tokio::test]
async fn actual_epistemic_extraction_keeps_its_matching_nodes_example() {
    let schema = serde_json::to_value(schemars::schema_for!(ExtractionOutput)).unwrap();
    let body = emitted_request(&schema, r#"{"nodes":[]}"#).await;
    assert_eq!(body["format"], schema);
    let prompt = body["system"].as_str().unwrap();
    let (_, example) = prompt
        .rsplit_once("Expected format example: ")
        .expect("Actual epistemic extraction keeps its example");
    let example: ExtractionOutput = serde_json::from_str(example).unwrap();
    assert_eq!(example.nodes.len(), 1);
    assert_eq!(
        example.nodes[0].node_type,
        sthira_core::epistemic::NodeType::Decision
    );
    assert_eq!(example.nodes[0].quote.as_deref(), Some("..."));
}

#[tokio::test]
async fn a_raw_node_schema_does_not_receive_a_nodes_wrapper_example() {
    let schema = serde_json::to_value(schemars::schema_for!(RawExtractedNode)).unwrap();
    let body = emitted_request(
        &schema,
        r#"{"node_type":"finding","statement":"A fact","quote":"A fact"}"#,
    )
    .await;
    assert_eq!(body["format"], schema);
    assert!(
        !body["system"].as_str().unwrap().contains("\"nodes\""),
        "A single node must not be prompted with a nodes wrapper"
    );
}

#[tokio::test]
async fn nested_epistemic_definitions_do_not_select_a_root_extraction_example() {
    let epistemic = serde_json::to_value(schemars::schema_for!(ExtractionOutput)).unwrap();
    let schema = json!({"title":"ResearchEnvelope","type":"object","properties":{"summary":{"type":"string"}},"required":["summary"],"$defs":{"ExtractionOutput":epistemic}});
    let body = emitted_request(&schema, r#"{"summary":"Research summary"}"#).await;
    assert_eq!(body["format"], schema);
    assert!(
        !body["system"]
            .as_str()
            .unwrap()
            .contains("Expected format example:"),
        "Nested definition names must not choose the root output shape"
    );
}

#[derive(serde::Deserialize)]
struct WireRequest {
    format: WireActionUnion,
}
#[derive(serde::Deserialize)]
struct WireActionUnion {
    #[serde(rename = "oneOf")]
    variants: Vec<WireActionVariant>,
}
#[derive(serde::Deserialize)]
struct WireActionVariant {
    properties: OrderedPropertyNames,
}
struct OrderedPropertyNames(Vec<String>);
impl<'de> serde::Deserialize<'de> for OrderedPropertyNames {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PropertiesVisitor;
        impl<'de> serde::de::Visitor<'de> for PropertiesVisitor {
            type Value = OrderedPropertyNames;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a properties map in its actual wire order")
            }
            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                mut map: M,
            ) -> Result<Self::Value, M::Error> {
                let mut keys = Vec::new();
                while let Some((key, _)) = map.next_entry::<String, serde::de::IgnoredAny>()? {
                    keys.push(key);
                }
                Ok(OrderedPropertyNames(keys))
            }
        }
        deserializer.deserialize_map(PropertiesVisitor)
    }
}

fn agent_schema() -> Value {
    serde_json::to_value(schemars::schema_for!(
        sthira_core::workspace_agent::AgentAction
    ))
    .unwrap()
}

async fn assert_type_first_and_unchanged(schema: &Value) {
    let (body, wire) = emitted_request_with_wire(
        schema,
        r#"{"type":"finish","summary":"Reviewed","handoff":"No further action."}"#,
    )
    .await;
    assert_eq!(
        body["format"], *schema,
        "All schema constraints and granted variants must remain identical"
    );
    assert_eq!(body["system"], format!("No source context\n\nRespond strictly with valid JSON conforming to the following JSON schema:\n{}", serde_json::to_string(schema).unwrap()), "The properties-order fix must not change the system prompt schema text");
    assert_eq!(body["options"], json!({"temperature":0}));
    assert_eq!(body["think"], false);
    let emitted: WireRequest = serde_json::from_str(&wire).unwrap();
    assert!(!emitted.format.variants.is_empty());
    for variant in emitted.format.variants {
        assert_eq!(variant.properties.0.first().map(String::as_str), Some("type"), "Each native action branch must emit its discriminator before optional or action-specific fields");
    }
}

#[tokio::test]
async fn full_agent_action_schema_emits_discriminator_first_without_changing_constraints_or_prompt()
{
    assert_type_first_and_unchanged(&agent_schema()).await;
}

#[tokio::test]
async fn narrowed_read_only_action_schema_keeps_its_exact_variants_and_discriminator_order() {
    let mut schema = agent_schema();
    schema["oneOf"].as_array_mut().unwrap().retain(|variant| {
        let tag = variant["properties"]["type"]["enum"][0].as_str().unwrap();
        !tag.starts_with("propose_")
    });
    assert_type_first_and_unchanged(&schema).await;
}

#[tokio::test]
async fn single_finish_action_keeps_enum_or_const_tag_and_required_order_unchanged() {
    let mut schema = agent_schema();
    schema["oneOf"]
        .as_array_mut()
        .unwrap()
        .retain(|variant| variant["properties"]["type"]["enum"][0] == "finish");
    assert_eq!(schema["oneOf"].as_array().unwrap().len(), 1);
    assert_type_first_and_unchanged(&schema).await;
    let discriminator = schema["oneOf"][0]["properties"]["type"]
        .as_object_mut()
        .unwrap();
    discriminator.remove("enum");
    discriminator.insert("const".into(), json!("finish"));
    assert_type_first_and_unchanged(&schema).await;
}

#[tokio::test]
async fn research_and_unrelated_or_malformed_unions_keep_their_original_wire_format() {
    let research = serde_json::to_value(schemars::schema_for!(GroundedExtractionOutput)).unwrap();
    let mut unrelated = agent_schema();
    unrelated["title"] = json!("AnotherTaggedOutput");
    let mut missing_required_tag = agent_schema();
    missing_required_tag["oneOf"][0]["required"] = json!([]);
    let mut empty = agent_schema();
    empty["oneOf"] = json!([]);
    let mut ambiguous = agent_schema();
    ambiguous["oneOf"][0]["properties"]["type"]["enum"] = json!(["first", "second"]);
    for schema in [research, unrelated, missing_required_tag, empty, ambiguous] {
        let (body, wire) = emitted_request_with_wire(&schema, "{}").await;
        assert_eq!(body["format"], schema);
        let original_format = format!("\"format\":{}", serde_json::to_string(&schema).unwrap());
        assert!(
            wire.contains(&original_format),
            "Non-action or malformed schemas must keep their existing serialization"
        );
    }
}
