use std::{fmt, sync::Arc};

use async_trait::async_trait;

use super::types::{AiRequest, AiResult};
use crate::model_config::ModelProviderType;

pub mod openai;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderType {
    OpenAiCompatible,
}

impl ProviderType {
    pub fn from_model_provider(value: ModelProviderType) -> Self {
        match value {
            ModelProviderType::OpenAiCompatible => Self::OpenAiCompatible,
        }
    }
}

#[derive(Clone)]
pub struct ProviderConfig {
    pub provider: ProviderType,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub timeout_ms: u64,
    pub max_results: usize,
}

impl fmt::Debug for ProviderConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProviderConfig")
            .field("provider", &self.provider)
            .field("base_url", &self.base_url)
            .field("api_key", &"<redacted>")
            .field("model", &self.model)
            .field("timeout_ms", &self.timeout_ms)
            .field("max_results", &self.max_results)
            .finish()
    }
}

#[async_trait]
pub trait AiProvider: Send + Sync {
    async fn process(&self, req: AiRequest) -> Result<Vec<AiResult>, String>;
}

pub fn build_provider(config: ProviderConfig) -> Result<Arc<dyn AiProvider>, String> {
    match config.provider {
        ProviderType::OpenAiCompatible => Ok(Arc::new(openai::OpenAiProvider::new(
            config.base_url,
            config.api_key,
            config.model,
            config.timeout_ms,
            config.max_results,
        )?)),
    }
}
