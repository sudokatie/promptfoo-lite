//! Ollama provider implementation (local models)

use async_trait::async_trait;
use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Instant;

use super::Provider;
use crate::error::{Error, Result};
use crate::types::{RequestConfig, Response};

const DEFAULT_OLLAMA_URL: &str = "http://localhost:11434";

/// Ollama local model provider
pub struct OllamaProvider {
    model: String,
    client: Client,
    base_url: String,
}

impl OllamaProvider {
    /// Create a new Ollama provider, using OLLAMA_HOST env var or default localhost
    pub fn new(model: String) -> Self {
        let base_url =
            std::env::var("OLLAMA_HOST").unwrap_or_else(|_| DEFAULT_OLLAMA_URL.to_string());
        Self {
            model,
            client: Client::new(),
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    /// Create with custom base URL
    pub fn with_base_url(model: String, base_url: String) -> Self {
        Self {
            model,
            client: Client::new(),
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    fn generate_url(&self) -> String {
        format!("{}/api/generate", self.base_url)
    }

    fn tags_url(&self) -> String {
        format!("{}/api/tags", self.base_url)
    }

    /// List available models
    pub async fn list_models(&self) -> Result<Vec<ModelInfo>> {
        let response = self.client.get(self.tags_url()).send().await?;

        if !response.status().is_success() {
            return Err(Error::Api {
                provider: "ollama".to_string(),
                message: format!("Failed to list models: HTTP {}", response.status()),
                retryable: false,
            });
        }

        let tags: TagsResponse = response.json().await?;
        Ok(tags.models)
    }
}

#[derive(Serialize)]
struct GenerateRequest {
    model: String,
    prompt: String,
    stream: bool,
    options: GenerateOptions,
}

#[derive(Serialize)]
struct GenerateOptions {
    temperature: f32,
    num_predict: u32,
}

#[derive(Deserialize)]
struct GenerateResponse {
    response: String,
    #[serde(default)]
    prompt_eval_count: u32,
    #[serde(default)]
    eval_count: u32,
    #[serde(default)]
    done: bool,
}

/// Streaming response chunk from Ollama
#[derive(Deserialize)]
struct StreamChunk {
    response: String,
    #[serde(default)]
    done: bool,
    #[serde(default)]
    prompt_eval_count: u32,
    #[serde(default)]
    eval_count: u32,
}

#[derive(Deserialize)]
struct TagsResponse {
    models: Vec<ModelInfo>,
}

/// Information about an Ollama model
#[derive(Debug, Clone, Deserialize)]
pub struct ModelInfo {
    pub name: String,
    pub size: u64,
    pub modified_at: String,
}

#[derive(Deserialize)]
struct ErrorResponse {
    error: String,
}

#[async_trait]
impl Provider for OllamaProvider {
    fn name(&self) -> &str {
        "ollama"
    }

    async fn complete(&self, prompt: &str, config: &RequestConfig) -> Result<Response> {
        let start = Instant::now();

        let request = GenerateRequest {
            model: self.model.clone(),
            prompt: prompt.to_string(),
            stream: config.stream,
            options: GenerateOptions {
                temperature: config.temperature,
                num_predict: config.max_tokens,
            },
        };

        let response = self
            .client
            .post(self.generate_url())
            .timeout(config.timeout)
            .json(&request)
            .send()
            .await
            .map_err(|e| {
                if e.is_connect() {
                    Error::Api {
                        provider: "ollama".to_string(),
                        message: format!(
                            "Cannot connect to Ollama at {}. Is it running?",
                            self.base_url
                        ),
                        retryable: true,
                    }
                } else {
                    Error::Http(e)
                }
            })?;

        let status = response.status();

        if !status.is_success() {
            let body = response.text().await?;
            let message = match serde_json::from_str::<ErrorResponse>(&body) {
                Ok(err) => err.error,
                Err(_) => format!("HTTP {}: {}", status, body),
            };
            return Err(Error::Api {
                provider: "ollama".to_string(),
                message,
                retryable: status.as_u16() >= 500,
            });
        }

        if config.stream {
            // Handle streaming response
            let mut content = String::new();
            let mut tokens_in = 0u32;
            let mut tokens_out = 0u32;
            let mut stream = response.bytes_stream();

            while let Some(chunk) = stream.next().await {
                let chunk = chunk?;
                let text = String::from_utf8_lossy(&chunk);

                // Ollama sends newline-delimited JSON
                for line in text.lines() {
                    if line.is_empty() {
                        continue;
                    }
                    if let Ok(chunk) = serde_json::from_str::<StreamChunk>(line) {
                        content.push_str(&chunk.response);
                        if chunk.done {
                            tokens_in = chunk.prompt_eval_count;
                            tokens_out = chunk.eval_count;
                        }
                    }
                }
            }

            let latency = start.elapsed();
            Ok(Response {
                content,
                tokens_in,
                tokens_out,
                latency,
            })
        } else {
            // Non-streaming response
            let body = response.text().await?;
            let generate_response: GenerateResponse = serde_json::from_str(&body)?;
            let latency = start.elapsed();

            Ok(Response {
                content: generate_response.response,
                tokens_in: generate_response.prompt_eval_count,
                tokens_out: generate_response.eval_count,
                latency,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provider_name() {
        let provider = OllamaProvider::new("llama3".into());
        assert_eq!(provider.name(), "ollama");
    }

    #[test]
    fn test_default_url() {
        let provider = OllamaProvider::new("llama3".into());
        assert_eq!(
            provider.generate_url(),
            "http://localhost:11434/api/generate"
        );
    }

    #[test]
    fn test_custom_url() {
        let provider =
            OllamaProvider::with_base_url("llama3".into(), "http://192.168.1.100:11434".into());
        assert_eq!(
            provider.generate_url(),
            "http://192.168.1.100:11434/api/generate"
        );
    }

    #[test]
    fn test_custom_url_trailing_slash() {
        let provider =
            OllamaProvider::with_base_url("llama3".into(), "http://localhost:11434/".into());
        assert_eq!(
            provider.generate_url(),
            "http://localhost:11434/api/generate"
        );
    }

    #[test]
    fn test_generate_request_serialization() {
        let request = GenerateRequest {
            model: "llama3".to_string(),
            prompt: "Hello".to_string(),
            stream: false,
            options: GenerateOptions {
                temperature: 0.7,
                num_predict: 100,
            },
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("llama3"));
        assert!(json.contains("num_predict"));
    }

    #[test]
    fn test_generate_response_parsing() {
        let json = r#"{
            "response": "Hello there!",
            "prompt_eval_count": 5,
            "eval_count": 10
        }"#;
        let response: GenerateResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.response, "Hello there!");
        assert_eq!(response.prompt_eval_count, 5);
        assert_eq!(response.eval_count, 10);
    }

    #[test]
    fn test_generate_response_missing_counts() {
        let json = r#"{"response": "Hello"}"#;
        let response: GenerateResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.response, "Hello");
        assert_eq!(response.prompt_eval_count, 0);
        assert_eq!(response.eval_count, 0);
    }

    #[test]
    fn test_tags_response_parsing() {
        let json = r#"{
            "models": [
                {"name": "llama3:latest", "size": 4000000000, "modified_at": "2024-01-01T00:00:00Z"},
                {"name": "codellama:7b", "size": 3500000000, "modified_at": "2024-01-02T00:00:00Z"}
            ]
        }"#;
        let response: TagsResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.models.len(), 2);
        assert_eq!(response.models[0].name, "llama3:latest");
    }

    #[test]
    fn test_tags_url() {
        let provider = OllamaProvider::new("llama3".into());
        assert_eq!(provider.tags_url(), "http://localhost:11434/api/tags");
    }
}
