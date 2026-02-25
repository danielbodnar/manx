#![allow(dead_code)]

use anyhow::Result;
use async_trait::async_trait;
use std::path::PathBuf;
use uuid::Uuid;

use crate::rag::embeddings::EmbeddingModel;
use crate::rag::vector_store::{VectorMatch, VectorStore};
use crate::rag::StoredChunk;

/// Local file-based vector store
///
/// Stores each chunk as a JSON file in `{index_path}/embeddings/`.
/// Queries load all files and compute cosine similarity.
pub struct LocalFileStore {
    embedding_dir: PathBuf,
}

impl LocalFileStore {
    pub fn new(index_path: &std::path::Path) -> Result<Self> {
        let embedding_dir = index_path.join("embeddings");
        std::fs::create_dir_all(&embedding_dir)?;
        Ok(Self { embedding_dir })
    }
}

#[async_trait]
impl VectorStore for LocalFileStore {
    async fn upsert_batch(&self, chunks: &[StoredChunk]) -> Result<usize> {
        let mut stored_count = 0usize;

        for chunk in chunks {
            let file_id = Uuid::new_v4().to_string();
            let file_path = self.embedding_dir.join(format!("{}.json", file_id));
            let json_content = serde_json::to_string_pretty(chunk)?;
            std::fs::write(&file_path, json_content)?;
            stored_count += 1;
        }

        Ok(stored_count)
    }

    async fn query(&self, vector: &[f32], top_k: usize, threshold: f32) -> Result<Vec<VectorMatch>> {
        if !self.embedding_dir.exists() {
            return Ok(vec![]);
        }

        let mut matches = Vec::new();
        let entries = std::fs::read_dir(&self.embedding_dir)?;

        for entry in entries.flatten() {
            if let Some(file_name) = entry.file_name().to_str() {
                if file_name.ends_with(".json") {
                    let content = std::fs::read_to_string(entry.path())?;
                    let chunk: StoredChunk = serde_json::from_str(&content)?;
                    let score = EmbeddingModel::cosine_similarity(vector, &chunk.embedding);

                    if score >= threshold {
                        matches.push(VectorMatch {
                            id: chunk.id.clone(),
                            score,
                            stored_chunk: Some(chunk),
                        });
                    }
                }
            }
        }

        matches.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
        matches.truncate(top_k);

        Ok(matches)
    }

    async fn delete_by_ids(&self, ids: &[String]) -> Result<()> {
        if !self.embedding_dir.exists() {
            return Ok(());
        }

        let id_set: std::collections::HashSet<&String> = ids.iter().collect();
        let entries = std::fs::read_dir(&self.embedding_dir)?;

        for entry in entries.flatten() {
            if let Some(file_name) = entry.file_name().to_str() {
                if file_name.ends_with(".json") {
                    if let Ok(content) = std::fs::read_to_string(entry.path()) {
                        if let Ok(chunk) = serde_json::from_str::<StoredChunk>(&content) {
                            if id_set.contains(&chunk.id) {
                                std::fs::remove_file(entry.path())?;
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }

    async fn get_by_id(&self, id: &str) -> Result<Option<StoredChunk>> {
        if !self.embedding_dir.exists() {
            return Ok(None);
        }

        let entries = std::fs::read_dir(&self.embedding_dir)?;

        for entry in entries.flatten() {
            if let Some(file_name) = entry.file_name().to_str() {
                if file_name.ends_with(".json") {
                    if let Ok(content) = std::fs::read_to_string(entry.path()) {
                        if let Ok(chunk) = serde_json::from_str::<StoredChunk>(&content) {
                            if chunk.id == id {
                                return Ok(Some(chunk));
                            }
                        }
                    }
                }
            }
        }

        Ok(None)
    }

    async fn health_check(&self) -> Result<()> {
        std::fs::create_dir_all(&self.embedding_dir)?;
        Ok(())
    }

    async fn count(&self) -> Result<usize> {
        if !self.embedding_dir.exists() {
            return Ok(0);
        }

        let count = std::fs::read_dir(&self.embedding_dir)?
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
