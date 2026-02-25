#![allow(dead_code)]

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::rag::vector_store::{VectorMatch, VectorStore};
use crate::rag::StoredChunk;

/// Cloudflare Vectorize REST API vector store
///
/// Uses the Vectorize v2 REST API for vector operations and keeps a local
/// content cache for full chunk hydration (Vectorize metadata is limited to ~10KB).
pub struct VectorizeStore {
    client: Client,
    account_id: String,
    api_token: String,
    index_name: String,
    base_url: String,
    content_cache_dir: PathBuf,
}

// --- Vectorize API types ---

#[derive(Serialize)]
struct CreateIndexRequest {
    name: String,
    config: IndexConfig,
}

#[derive(Serialize)]
struct IndexConfig {
    dimensions: usize,
    metric: String,
}

#[derive(Deserialize)]
struct ApiResponse<T> {
    success: bool,
    result: Option<T>,
    errors: Vec<ApiError>,
}

#[derive(Deserialize)]
struct ApiError {
    #[allow(dead_code)]
    code: Option<i64>,
    message: String,
}

#[derive(Serialize)]
struct NdjsonVector {
    id: String,
    values: Vec<f32>,
    metadata: serde_json::Value,
}

#[derive(Serialize)]
struct QueryRequest {
    vector: Vec<f32>,
    #[serde(rename = "topK")]
    top_k: usize,
    #[serde(rename = "returnMetadata")]
    return_metadata: String,
}

#[derive(Deserialize)]
struct QueryResponse {
    matches: Vec<QueryMatch>,
}

#[derive(Deserialize)]
struct QueryMatch {
    id: String,
    score: f32,
    #[allow(dead_code)]
    metadata: Option<serde_json::Value>,
}

#[derive(Serialize)]
struct DeleteByIdsRequest {
    ids: Vec<String>,
}

impl VectorizeStore {
    pub fn new(
        account_id: String,
        api_token: String,
        index_name: String,
        content_cache_dir: PathBuf,
    ) -> Result<Self> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()?;

        let base_url = format!(
            "https://api.cloudflare.com/client/v4/accounts/{}/vectorize/v2/indexes/{}",
            account_id, index_name
        );

        std::fs::create_dir_all(&content_cache_dir)?;

        Ok(Self {
            client,
            account_id,
            api_token,
            index_name,
            base_url,
            content_cache_dir,
        })
    }

    /// Ensure the Vectorize index exists, creating it if necessary
    pub async fn ensure_index(&self, dimensions: usize) -> Result<()> {
        let url = format!(
            "https://api.cloudflare.com/client/v4/accounts/{}/vectorize/v2/indexes/{}",
            self.account_id, self.index_name
        );

        let resp = self
            .client
            .get(&url)
            .header("Authorization", format!("Bearer {}", self.api_token))
            .send()
            .await?;

        if resp.status().is_success() {
            log::info!("Vectorize index '{}' already exists", self.index_name);
            return Ok(());
        }

        if resp.status().as_u16() == 404 {
            log::info!(
                "Creating Vectorize index '{}' with {} dimensions",
                self.index_name,
                dimensions
            );

            let create_url = format!(
                "https://api.cloudflare.com/client/v4/accounts/{}/vectorize/v2/indexes",
                self.account_id
            );

            let create_req = CreateIndexRequest {
                name: self.index_name.clone(),
                config: IndexConfig {
                    dimensions,
                    metric: "cosine".to_string(),
                },
            };

            let create_resp = self
                .client
                .post(&create_url)
                .header("Authorization", format!("Bearer {}", self.api_token))
                .header("Content-Type", "application/json")
                .json(&create_req)
                .send()
                .await?;

            if !create_resp.status().is_success() {
                let error_text = create_resp.text().await.unwrap_or_default();
                return Err(anyhow!(
                    "Failed to create Vectorize index: {}",
                    error_text
                ));
            }

            log::info!("Created Vectorize index '{}'", self.index_name);
            return Ok(());
        }

        let error_text = resp.text().await.unwrap_or_default();
        Err(anyhow!(
            "Failed to check Vectorize index status: {}",
            error_text
        ))
    }

    /// Save a StoredChunk to the local content cache
    fn cache_chunk(&self, chunk: &StoredChunk) -> Result<()> {
        let cache_path = self.content_cache_dir.join(format!("{}.json", chunk.id));
        let json = serde_json::to_string(chunk)?;
        std::fs::write(cache_path, json)?;
        Ok(())
    }

    /// Load a StoredChunk from the local content cache
    fn load_cached_chunk(&self, id: &str) -> Result<Option<StoredChunk>> {
        let cache_path = self.content_cache_dir.join(format!("{}.json", id));
        if !cache_path.exists() {
            return Ok(None);
        }
        let content = std::fs::read_to_string(cache_path)?;
        let chunk: StoredChunk = serde_json::from_str(&content)?;
        Ok(Some(chunk))
    }

    /// Build truncated metadata for Vectorize (stay under ~10KB)
    fn build_metadata(chunk: &StoredChunk) -> serde_json::Value {
        let excerpt: String = chunk.content.chars().take(500).collect();
        serde_json::json!({
            "content_excerpt": excerpt,
            "source_path": chunk.source_path.to_string_lossy(),
            "title": chunk.title,
            "section": chunk.section,
            "chunk_index": chunk.chunk_index,
            "file_type": chunk.metadata.file_type,
        })
    }
}

#[async_trait]
impl VectorStore for VectorizeStore {
    async fn upsert_batch(&self, chunks: &[StoredChunk]) -> Result<usize> {
        if chunks.is_empty() {
            return Ok(0);
        }

        // Build NDJSON payload
        let mut ndjson = String::new();
        for chunk in chunks {
            // Cache full content locally
            self.cache_chunk(chunk)?;

            let vector = NdjsonVector {
                id: chunk.id.clone(),
                values: chunk.embedding.clone(),
                metadata: Self::build_metadata(chunk),
            };
            ndjson.push_str(&serde_json::to_string(&vector)?);
            ndjson.push('\n');
        }

        let url = format!("{}/upsert", self.base_url);
        let resp = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_token))
            .header("Content-Type", "application/x-ndjson")
            .body(ndjson)
            .send()
            .await?;

        if !resp.status().is_success() {
            let error_text = resp.text().await.unwrap_or_default();
            return Err(anyhow!("Vectorize upsert failed: {}", error_text));
        }

        log::debug!("Upserted {} vectors to Vectorize", chunks.len());
        Ok(chunks.len())
    }

    async fn query(&self, vector: &[f32], top_k: usize, _threshold: f32) -> Result<Vec<VectorMatch>> {
        let url = format!("{}/query", self.base_url);

        let query_req = QueryRequest {
            vector: vector.to_vec(),
            top_k,
            return_metadata: "all".to_string(),
        };

        let resp = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_token))
            .header("Content-Type", "application/json")
            .json(&query_req)
            .send()
            .await?;

        if !resp.status().is_success() {
            let error_text = resp.text().await.unwrap_or_default();
            return Err(anyhow!("Vectorize query failed: {}", error_text));
        }

        let api_resp: ApiResponse<QueryResponse> = resp.json().await?;

        if !api_resp.success {
            let error_msg = api_resp
                .errors
                .iter()
                .map(|e| e.message.clone())
                .collect::<Vec<_>>()
                .join("; ");
            return Err(anyhow!("Vectorize query error: {}", error_msg));
        }

        let query_result = api_resp
            .result
            .ok_or_else(|| anyhow!("No result in Vectorize query response"))?;

        // Hydrate full content from local cache
        let mut matches = Vec::new();
        for m in query_result.matches {
            let stored_chunk = self.load_cached_chunk(&m.id)?;
            matches.push(VectorMatch {
                id: m.id,
                score: m.score,
                stored_chunk,
            });
        }

        Ok(matches)
    }

    async fn delete_by_ids(&self, ids: &[String]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }

        let url = format!("{}/delete_by_ids", self.base_url);
        let req = DeleteByIdsRequest {
            ids: ids.to_vec(),
        };

        let resp = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_token))
            .header("Content-Type", "application/json")
            .json(&req)
            .send()
            .await?;

        if !resp.status().is_success() {
            let error_text = resp.text().await.unwrap_or_default();
            return Err(anyhow!("Vectorize delete failed: {}", error_text));
        }

        // Also clean up local cache
        for id in ids {
            let cache_path = self.content_cache_dir.join(format!("{}.json", id));
            let _ = std::fs::remove_file(cache_path);
        }

        Ok(())
    }

    async fn get_by_id(&self, id: &str) -> Result<Option<StoredChunk>> {
        self.load_cached_chunk(id)
    }

    async fn health_check(&self) -> Result<()> {
        let url = format!(
            "https://api.cloudflare.com/client/v4/accounts/{}/vectorize/v2/indexes/{}",
            self.account_id, self.index_name
        );

        let resp = self
            .client
            .get(&url)
            .header("Authorization", format!("Bearer {}", self.api_token))
            .send()
            .await?;

        if resp.status().is_success() {
            Ok(())
        } else {
            let error_text = resp.text().await.unwrap_or_default();
            Err(anyhow!(
                "Vectorize health check failed: {}",
                error_text
            ))
        }
    }

    async fn count(&self) -> Result<usize> {
        // Vectorize doesn't have a direct count endpoint; estimate from local cache
        if !self.content_cache_dir.exists() {
            return Ok(0);
        }

        let count = std::fs::read_dir(&self.content_cache_dir)?
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_str()
                    .map(|n| n.ends_with(".json"))
                    .unwrap_or(false)
            })
            .count();

        Ok(count)
    }
}
