//! Real loopback HTTP integration, with synthetic responses, not live model quality.
use sthira_core::retrieval::{index::EmbeddingBackend, ollama::LocalOllamaEmbeddings};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
async fn service(status: u16, value: serde_json::Value) -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = [0; 16384];
        let n = socket.read(&mut buf).await.unwrap();
        assert!(n > 0);
        let body = value.to_string();
        socket.write_all(format!("HTTP/1.1 {status} QA\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
    });
    (url, task)
}
#[tokio::test]
async fn embedding_service_errors_never_become_synthetic_success() {
    for (status, value) in [
        (500, serde_json::json!({"error":"offline"})),
        (200, serde_json::json!({"embeddings":[[1,0],[0,1]]})),
        (200, serde_json::json!({"embeddings":[["invalid",0]]})),
        (200, serde_json::json!({"embeddings":[[1,0,0]]})),
    ] {
        let (url, task) = service(status, value).await;
        let b = LocalOllamaEmbeddings::new("qa", "qa-embedding", &url, 2).unwrap();
        assert!(b.embed(&["Saved QA text.".into()]).await.is_err());
        task.await.unwrap();
    }
}
#[tokio::test]
async fn compatible_vectors_and_actual_model_digest_are_required() {
    let (url, task) = service(200, serde_json::json!({"embeddings":[[1,0]]})).await;
    let b = LocalOllamaEmbeddings::new("qa", "qa-embedding", &url, 2).unwrap();
    assert_eq!(
        b.embed(&["Saved QA text.".into()]).await.unwrap(),
        vec![vec![1., 0.]]
    );
    task.await.unwrap();
    for digest in [
        None,
        Some("bad"),
        Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
    ] {
        let (url, task) = service(
            200,
            serde_json::json!({"models":[{"name":"qa-embedding","digest":digest}]}),
        )
        .await;
        let b = LocalOllamaEmbeddings::new("qa", "qa-embedding", &url, 2).unwrap();
        assert_eq!(
            b.space().await.is_ok(),
            digest.is_some_and(|d| d.len() == 64)
        );
        task.await.unwrap();
    }
}
#[test]
fn remote_credentials_and_ambiguous_configuration_are_rejected() {
    for url in [
        "https://example.com",
        "http://127.0.0.1?token=private",
        "http://user:pass@localhost",
        "http://localhost/other",
    ] {
        assert!(LocalOllamaEmbeddings::new("qa", "embedding", url, 2).is_err());
    }
    assert!(LocalOllamaEmbeddings::new("qa", "embedding", "http://localhost:11434", 0).is_err());
}
