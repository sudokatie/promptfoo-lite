//! Model providers (OpenAI, Anthropic, Ollama, etc.)

pub mod openai;
pub mod anthropic;
pub mod ollama;
pub mod openrouter;
pub mod resolver;

use async_trait::async_trait;
use crate::error::Result;
use crate::types::{Response, RequestConfig};

/// Trait for model providers
#[async_trait]
pub trait Provider: Send + Sync {
    /// Get the provider name
    fn name(&self) -> &str;

    /// Complete a prompt
    async fn complete(&self, prompt: &str, config: &RequestConfig) -> Result<Response>;
}
