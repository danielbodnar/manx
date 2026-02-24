use anyhow::{anyhow, Result};
use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use super::{EmbeddingProvider as ProviderTrait, ProviderInfo};

/// VoyageAI API embedding provider
///
/// Wire-compatible with the OpenAI embedding format.
/// Endpoint: https://api.voyageai.com/v1/embeddings
pub struct VoyageAiProvider {
    client: Client,
    api_key: String,
    model: String,
    dimension: Option<usize>,
}

#[derive(Serialize)]
struct EmbeddingRequest {
    input: String,
    model: String,
    encoding_format: String,
}

#[derive(Deserialize)]
struct EmbeddingResponse {
    data: Vec<EmbeddingData>,
    #[allow(dead_code)]
    model: String,
    usage: Usage,
}

#[derive(Deserialize)]
struct EmbeddingData {
    embedding: Vec<f32>,
    #[allow(dead_code)]
    index: usize,
}

#[derive(Deserialize)]
struct Usage {
    #[allow(dead_code)]
    prompt_tokens: u32,
    total_tokens: u32,
}

impl VoyageAiProvider {
    pub fn new(api_key: String, model: String) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .unwrap();

        Self {
            client,
            api_key,
            model,
            dimension: None,
        }
    }

    async fn call_api(&self, text: &str) -> Result<Vec<f32>> {
        let request = EmbeddingRequest {
            input: text.to_string(),
            model: self.model.clone(),
            encoding_format: "float".to_string(),
        };

        let response = self
            .client
            .post("https://api.voyageai.com/v1/embeddings")
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(anyhow!(
                "VoyageAI API error: HTTP {} - {}",
                status,
                error_text
            ));
        }

        let embedding_response: EmbeddingResponse = response.json().await?;

        if embedding_response.data.is_empty() {
            return Err(anyhow!("No embeddings returned from VoyageAI API"));
        }

        log::debug!(
            "VoyageAI API usage: {} total tokens",
            embedding_response.usage.total_tokens
        );

        Ok(embedding_response.data[0].embedding.clone())
    }

    /// Get known model info: (dimension, max_input_tokens)
    pub fn get_model_info(model: &str) -> (usize, usize) {
        match model {
            "voyage-code-3" => (1024, 16000),
            "voyage-3" => (1024, 32000),
            "voyage-3-lite" => (512, 32000),
            "voyage-code-2" => (1536, 16000),
            "voyage-2" => (1024, 4000),
            _ => (1024, 16000), // Default to voyage-code-3 dimensions
        }
    }
}

#[async_trait]
impl ProviderTrait for VoyageAiProvider {
    async fn embed_text(&self, text: &str) -> Result<Vec<f32>> {
        if text.trim().is_empty() {
            return Err(anyhow!("Cannot embed empty text"));
        }

        let (_, max_chars) = Self::get_model_info(&self.model);
        let truncated_text = if text.len() > max_chars {
            &text[..max_chars]
        } else {
            text
        };

        self.call_api(truncated_text).await
    }

    async fn get_dimension(&self) -> Result<usize> {
        if let Some(dim) = self.dimension {
            Ok(dim)
        } else {
            let (dim, _) = Self::get_model_info(&self.model);
            Ok(dim)
        }
    }

    async fn health_check(&self) -> Result<()> {
        self.call_api("test").await.map(|_| ())
    }

    fn get_info(&self) -> ProviderInfo {
        let (_, max_length) = Self::get_model_info(&self.model);

        ProviderInfo {
            name: "VoyageAI Embeddings".to_string(),
            provider_type: "voyageai".to_string(),
            model_name: Some(self.model.clone()),
            description: format!("VoyageAI embeddings model: {}", self.model),
            max_input_length: Some(max_length),
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
