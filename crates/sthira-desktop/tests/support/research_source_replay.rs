//! Captured-input QA only. This does not test live web search or fresh source fetching.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use sthira_core::{db::search_repo, search::ScrapedWebDocument, Engine};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub struct SourceReplay {
    pub documents: Vec<ScrapedWebDocument>,
    pub manifest: Value,
    pub endpoint: String,
    calls: Arc<Mutex<Vec<String>>>,
    server: tokio::task::JoinHandle<()>,
}
pub fn validate(value: &Value, now: i64) -> Result<Vec<ScrapedWebDocument>, String> {
    if value["version"] != 1 {
        return Err("Unsupported source replay version".into());
    }
    let docs = value["documents"]
        .as_array()
        .ok_or("Missing captured documents")?;
    if docs.len() != 2 {
        return Err("The matched replay requires exactly two primary documents".into());
    }
    let mut documents = vec![];
    for (index, number) in ["6585", "9110"].iter().enumerate() {
        let entry = &docs[index];
        let document: ScrapedWebDocument = serde_json::from_value(entry["document"].clone())
            .map_err(|_| "Invalid captured document")?;
        if document.url != format!("https://www.rfc-editor.org/rfc/rfc{number}.txt")
            || document.content_md.len() < 200
            || document.title.trim().is_empty()
        {
            return Err("Captured primary source identity/body invalid".into());
        }
        let timestamp = document.fetched_at.ok_or("Missing original fetch time")?;
        if timestamp > now || now.saturating_sub(timestamp) >= 86_400_000 {
            return Err("Captured source is outside the QA replay freshness window".into());
        }
        if entry["raw_content_sha256"]
            != format!("{:x}", Sha256::digest(document.content_md.as_bytes()))
        {
            return Err("Captured source hash mismatch".into());
        }
        documents.push(document);
    }
    Ok(documents)
}
impl SourceReplay {
    pub async fn open(path: &Path, now: i64) -> Self {
        assert!(path.is_absolute());
        let manifest: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let documents =
            validate(&manifest, now).expect("Refusing invalid or expired source replay input");
        let body=json!({"results":documents.iter().map(|doc|json!({"url":doc.url,"title":doc.title,"content":"Captured primary text; full original body supplied through the QA cache."})).collect::<Vec<_>>()}).to_string();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let calls = Arc::new(Mutex::new(vec![]));
        let recorded = calls.clone();
        let server = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut buffer = vec![];
                let mut chunk = [0; 4096];
                loop {
                    let count = socket.read(&mut chunk).await.unwrap_or(0);
                    if count == 0 {
                        break;
                    }
                    buffer.extend_from_slice(&chunk[..count]);
                    if buffer.windows(4).any(|bytes| bytes == b"\r\n\r\n") || buffer.len() > 16384 {
                        break;
                    }
                }
                recorded.lock().unwrap().push(
                    String::from_utf8_lossy(&buffer)
                        .lines()
                        .next()
                        .unwrap_or("")
                        .to_owned(),
                );
                let response=format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
                let _ = socket.write_all(response.as_bytes()).await;
            }
        });
        Self {
            documents,
            manifest,
            endpoint,
            calls,
            server,
        }
    }
    pub fn seed(&self, engine: &Engine) {
        for doc in &self.documents {
            search_repo::save_cached_web_document(
                &engine.db().writer(),
                doc,
                doc.fetched_at.unwrap(),
            )
            .unwrap();
        }
    }
    pub fn report(&self) -> Value {
        json!({"layer":"live model with captured primary-source replay; loopback search and seeded cache, not live search/fetch or native GUI","input":self.manifest,"search_requests":*self.calls.lock().unwrap()})
    }
}
impl Drop for SourceReplay {
    fn drop(&mut self) {
        self.server.abort();
    }
}

#[test]
fn replay_refuses_wrong_hash_identity_and_expired_fetch_time() {
    let body = "A captured primary-source paragraph. ".repeat(10);
    let now = 1_700_000_000_000_i64;
    let value = json!({"version":1,"documents":(["6585","9110"].map(|number|json!({"document":{"url":format!("https://www.rfc-editor.org/rfc/rfc{number}.txt"),"title":format!("RFC {number}"),"content_md":body,"published_date":null,"fetched_at":now-1000,"from_cache":false},"raw_content_sha256":format!("{:x}",Sha256::digest(body.as_bytes()))}))) });
    assert_eq!(validate(&value, now).unwrap().len(), 2);
    for mutation in ["hash", "identity", "expired"] {
        let mut changed = value.clone();
        match mutation {
            "hash" => changed["documents"][0]["raw_content_sha256"] = json!("wrong"),
            "identity" => {
                changed["documents"][0]["document"]["url"] = json!("https://example.test/wrong")
            }
            _ => changed["documents"][0]["document"]["fetched_at"] = json!(now - 86_400_001),
        };
        assert!(validate(&changed, now).is_err());
    }
}
