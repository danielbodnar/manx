use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};

/// VoyageAI reranker client
///
/// Uses the VoyageAI `/v1/rerank` endpoint (e.g. rerank-2.5) to reorder
/// search results by cross-encoder relevance scoring.
pub struct VoyageReranker {
    client: Client,
    api_key: String,
    model: String,
}

#[derive(Serialize)]
struct RerankRequest {
    query: String,
    documents: Vec<String>,
    model: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_k: Option<usize>,
}

#[derive(Deserialize)]
struct RerankResponse {
    data: Vec<RerankResult>,
    #[allow(dead_code)]
    usage: RerankUsage,
}

#[derive(Deserialize)]
struct RerankResult {
    index: usize,
    relevance_score: f32,
}

#[derive(Deserialize)]
struct RerankUsage {
    #[allow(dead_code)]
    total_tokens: u32,
}

impl VoyageReranker {
    pub fn new(api_key: String, model: String) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .unwrap();

        Self {
            client,
            api_key,
            model,
        }
    }

    /// Rerank documents given a query.
    /// Returns a vec of (original_index, relevance_score) sorted by score descending.
    pub async fn rerank(
        &self,
        query: &str,
        documents: &[String],
        top_k: Option<usize>,
    ) -> Result<Vec<(usize, f32)>> {
        if documents.is_empty() {
            return Ok(vec![]);
        }

        let request = RerankRequest {
            query: query.to_string(),
            documents: documents.to_vec(),
            model: self.model.clone(),
            top_k,
        };

        let response = self
            .client
            .post("https://api.voyageai.com/v1/rerank")
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(anyhow!(
                "VoyageAI rerank error: HTTP {} - {}",
                status,
                error_text
            ));
        }

        let rerank_response: RerankResponse = response.json().await?;

        log::debug!(
            "VoyageAI rerank usage: {} total tokens",
            rerank_response.usage.total_tokens
        );

        let mut results: Vec<(usize, f32)> = rerank_response
            .data
            .into_iter()
            .map(|r| (r.index, r.relevance_score))
            .collect();

        // Sort by relevance score descending
        results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

        Ok(results)
    }
}
