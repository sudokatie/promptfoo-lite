//! Model providers (OpenAI, Anthropic, Ollama, etc.)

pub mod anthropic;
pub mod ollama;
pub mod openai;
pub mod openrouter;
pub mod resolver;

use crate::error::Result;
use crate::types::{RequestConfig, Response};
use async_trait::async_trait;

/// Trait for model providers
#[async_trait]
pub trait Provider: Send + Sync {
    /// Get the provider name
    fn name(&self) -> &str;

    /// Complete a prompt
    async fn complete(&self, prompt: &str, config: &RequestConfig) -> Result<Response>;
}
