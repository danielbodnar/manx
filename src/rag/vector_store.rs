#![allow(dead_code)]

use anyhow::Result;
use async_trait::async_trait;

use crate::rag::{RagSearchResult, StoredChunk};

/// Match result from a vector query
#[derive(Debug, Clone)]
pub struct VectorMatch {
    pub id: String,
    pub score: f32,
    pub stored_chunk: Option<StoredChunk>,
}

/// Abstract vector storage backend
#[async_trait]
pub trait VectorStore: Send + Sync {
    /// Insert or update a batch of chunks with their embeddings
    async fn upsert_batch(&self, chunks: &[StoredChunk]) -> Result<usize>;

    /// Query the store with a vector, returning top_k matches
    async fn query(&self, vector: &[f32], top_k: usize, threshold: f32) -> Result<Vec<VectorMatch>>;

    /// Delete vectors by their IDs
    async fn delete_by_ids(&self, ids: &[String]) -> Result<()>;

    /// Retrieve a single stored chunk by ID
    async fn get_by_id(&self, id: &str) -> Result<Option<StoredChunk>>;

    /// Check if the store is healthy and accessible
    async fn health_check(&self) -> Result<()>;

    /// Get total count of stored vectors (best-effort)
    async fn count(&self) -> Result<usize>;
}

impl VectorMatch {
    /// Convert a VectorMatch into a RagSearchResult, using the stored chunk data
    pub fn into_search_result(self) -> Option<RagSearchResult> {
        self.stored_chunk.map(|chunk| RagSearchResult {
            id: chunk.id,
            content: chunk.content,
            source_path: chunk.source_path,
            source_type: chunk.source_type,
            title: chunk.title,
            section: chunk.section,
            score: self.score,
            chunk_index: chunk.chunk_index,
            metadata: chunk.metadata,
        })
    }
}
