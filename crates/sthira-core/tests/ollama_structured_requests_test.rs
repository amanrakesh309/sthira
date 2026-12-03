//! Native adapter contract: enforce the supplied schema without an unbounded thinking phase.
use serde_json::json;
use sthira_core::{llm::OllamaProvider, Locality, ModelProvider};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[tokio::test]
async fn native_json_sends_schema_and_disables_thinking_for_the_selected_model() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let schema = json!({"type":"object","properties":{"ok":{"type":"boolean"}},"required":["ok"],"additionalProperties":false});
    let expected = schema.clone();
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
        let body: serde_json::Value = serde_json::from_slice(&bytes[end..end + length]).unwrap();
        assert_eq!(body["format"], expected);
        assert_eq!(body["think"], false);
        assert_eq!(body["model"], "explicit-selected-model");
        assert_eq!(body["stream"], false);
        assert_eq!(body["options"]["temperature"], 0);
        assert!(body["system"]
            .as_str()
            .unwrap()
            .contains("No source context"));
        assert_eq!(body["prompt"], "Return the connection-test JSON.");
        let response = json!({"response":"{\"ok\":true}"}).to_string();
        socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",response.len()).as_bytes()).await.unwrap();
    });
    let provider = OllamaProvider::with_host("explicit-selected-model", endpoint, Locality::Local);
    assert_eq!(
        provider
            .generate_json(
                &schema,
                "No source context",
                "Return the connection-test JSON."
            )
            .await
            .unwrap(),
        "{\"ok\":true}"
    );
    server.await.unwrap();
}
