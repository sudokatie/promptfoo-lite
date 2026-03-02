//! OpenRouter provider implementation

use async_trait::async_trait;
use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Instant;

use super::Provider;
use crate::error::{Error, Result};
use crate::types::{RequestConfig, Response};

const OPENROUTER_API_URL: &str = "https://openrouter.ai/api/v1/chat/completions";

/// OpenRouter API provider (unified access to multiple models)
pub struct OpenRouterProvider {
    api_key: String,
    model: String,
    client: Client,
    base_url: Option<String>,
}

impl OpenRouterProvider {
    /// Create a new OpenRouter provider
    pub fn new(api_key: String, model: String) -> Self {
        Self {
            api_key,
            model,
            client: Client::new(),
            base_url: None,
        }
    }

    /// Create with custom base URL (for testing)
    pub fn with_base_url(api_key: String, model: String, base_url: String) -> Self {
        Self {
            api_key,
            model,
            client: Client::new(),
            base_url: Some(base_url),
        }
    }

    fn api_url(&self) -> String {
        self.base_url
            .as_ref()
            .map(|url| format!("{}/api/v1/chat/completions", url.trim_end_matches('/')))
            .unwrap_or_else(|| OPENROUTER_API_URL.to_string())
    }
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<Message>,
    temperature: f32,
    max_tokens: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    stream: bool,
}

#[derive(Serialize, Deserialize)]
struct Message {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Choice {
    message: Message,
}

#[derive(Deserialize)]
struct Usage {
    prompt_tokens: u32,
    completion_tokens: u32,
}

#[derive(Deserialize)]
struct ErrorResponse {
    error: ApiError,
}

#[derive(Deserialize)]
struct ApiError {
    message: String,
    #[serde(rename = "type")]
    error_type: Option<String>,
}

/// Streaming response chunk (OpenAI-compatible SSE format)
#[derive(Deserialize)]
struct StreamChunk {
    choices: Vec<StreamChoice>,
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct StreamChoice {
    delta: Option<Delta>,
}

#[derive(Deserialize)]
struct Delta {
    content: Option<String>,
}

#[async_trait]
impl Provider for OpenRouterProvider {
    fn name(&self) -> &str {
        "openrouter"
    }

    async fn complete(&self, prompt: &str, config: &RequestConfig) -> Result<Response> {
        let start = Instant::now();

        let request = ChatRequest {
            model: self.model.clone(),
            messages: vec![Message {
                role: "user".to_string(),
                content: prompt.to_string(),
            }],
            temperature: config.temperature,
            max_tokens: config.max_tokens,
            stream: config.stream,
        };

        let response = self
            .client
            .post(self.api_url())
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .header(
                "HTTP-Referer",
                "https://github.com/sudokatie/promptfoo-lite",
            )
            .header("X-Title", "promptfoo-lite")
            .timeout(config.timeout)
            .json(&request)
            .send()
            .await?;

        let status = response.status();

        if !status.is_success() {
            let body = response.text().await?;
            let retryable = status.as_u16() == 429 || status.as_u16() >= 500;
            let message = match serde_json::from_str::<ErrorResponse>(&body) {
                Ok(err) => err.error.message,
                Err(_) => format!("HTTP {}: {}", status, body),
            };
            return Err(Error::Api {
                provider: "openrouter".to_string(),
                message,
                retryable,
            });
        }

        if config.stream {
            // Handle streaming response (SSE format)
            let mut content = String::new();
            let mut tokens_in = 0u32;
            let mut tokens_out = 0u32;
            let mut stream = response.bytes_stream();

            while let Some(chunk) = stream.next().await {
                let chunk = chunk?;
                let text = String::from_utf8_lossy(&chunk);

                for line in text.lines() {
                    if line.starts_with("data: ") {
                        let data = &line[6..];
                        if data == "[DONE]" {
                            continue;
                        }
                        if let Ok(chunk) = serde_json::from_str::<StreamChunk>(data) {
                            for choice in chunk.choices {
                                if let Some(delta) = choice.delta {
                                    if let Some(c) = delta.content {
                                        content.push_str(&c);
                                    }
                                }
                            }
                            if let Some(usage) = chunk.usage {
                                tokens_in = usage.prompt_tokens;
                                tokens_out = usage.completion_tokens;
                            }
                        }
                    }
                }
            }

            // Estimate tokens if not provided in stream
            if tokens_out == 0 {
                tokens_out = (content.len() / 4) as u32;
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
            let chat_response: ChatResponse = serde_json::from_str(&body)?;
            let latency = start.elapsed();

            let content = chat_response
                .choices
                .first()
                .map(|c| c.message.content.clone())
                .unwrap_or_default();

            let (tokens_in, tokens_out) = chat_response
                .usage
                .map(|u| (u.prompt_tokens, u.completion_tokens))
                .unwrap_or((0, 0));

            Ok(Response {
                content,
                tokens_in,
                tokens_out,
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
        let provider = OpenRouterProvider::new("key".into(), "anthropic/claude-3-haiku".into());
        assert_eq!(provider.name(), "openrouter");
    }

    #[test]
    fn test_api_url_default() {
        let provider = OpenRouterProvider::new("key".into(), "model".into());
        assert_eq!(provider.api_url(), OPENROUTER_API_URL);
    }

    #[test]
    fn test_api_url_custom() {
        let provider = OpenRouterProvider::with_base_url(
            "key".into(),
            "model".into(),
            "http://localhost:8080".into(),
        );
        assert_eq!(
            provider.api_url(),
            "http://localhost:8080/api/v1/chat/completions"
        );
    }

    #[test]
    fn test_chat_request_serialization() {
        let request = ChatRequest {
            model: "anthropic/claude-3-haiku".to_string(),
            messages: vec![Message {
                role: "user".to_string(),
                content: "Hello".to_string(),
            }],
            temperature: 0.7,
            max_tokens: 100,
            stream: false,
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("anthropic/claude-3-haiku"));
        assert!(json.contains("Hello"));
    }

    #[test]
    fn test_chat_response_parsing() {
        let json = r#"{
            "choices": [{"message": {"role": "assistant", "content": "Hi!"}}],
            "usage": {"prompt_tokens": 10, "completion_tokens": 5}
        }"#;
        let response: ChatResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.choices[0].message.content, "Hi!");
        assert_eq!(response.usage.unwrap().prompt_tokens, 10);
    }
}
