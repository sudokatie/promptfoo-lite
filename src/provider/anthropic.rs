//! Anthropic provider implementation

use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Instant;

use super::Provider;
use crate::error::{Error, Result};
use crate::types::{RequestConfig, Response};

const ANTHROPIC_API_URL: &str = "https://api.anthropic.com/v1/messages";
const ANTHROPIC_VERSION: &str = "2023-06-01";

/// Anthropic API provider
pub struct AnthropicProvider {
    api_key: String,
    model: String,
    client: Client,
    base_url: Option<String>,
}

impl AnthropicProvider {
    /// Create a new Anthropic provider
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
            .map(|url| format!("{}/v1/messages", url.trim_end_matches('/')))
            .unwrap_or_else(|| ANTHROPIC_API_URL.to_string())
    }
}

#[derive(Serialize)]
struct MessagesRequest {
    model: String,
    messages: Vec<Message>,
    max_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
}

#[derive(Serialize, Deserialize)]
struct Message {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct MessagesResponse {
    content: Vec<ContentBlock>,
    usage: Usage,
}

#[derive(Deserialize)]
struct ContentBlock {
    #[serde(rename = "type")]
    content_type: String,
    text: Option<String>,
}

#[derive(Deserialize)]
struct Usage {
    input_tokens: u32,
    output_tokens: u32,
}

#[derive(Deserialize)]
struct ErrorResponse {
    error: ApiError,
}

#[derive(Deserialize)]
struct ApiError {
    #[serde(rename = "type")]
    error_type: String,
    message: String,
}

#[async_trait]
impl Provider for AnthropicProvider {
    fn name(&self) -> &str {
        "anthropic"
    }

    async fn complete(&self, prompt: &str, config: &RequestConfig) -> Result<Response> {
        let start = Instant::now();

        let request = MessagesRequest {
            model: self.model.clone(),
            messages: vec![Message {
                role: "user".to_string(),
                content: prompt.to_string(),
            }],
            max_tokens: config.max_tokens,
            temperature: Some(config.temperature),
        };

        let response = self
            .client
            .post(self.api_url())
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", ANTHROPIC_VERSION)
            .header("Content-Type", "application/json")
            .timeout(config.timeout)
            .json(&request)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            let retryable = status.as_u16() == 429 || status.as_u16() >= 500;
            let message = match serde_json::from_str::<ErrorResponse>(&body) {
                Ok(err) => format!("{}: {}", err.error.error_type, err.error.message),
                Err(_) => format!("HTTP {}: {}", status, body),
            };
            return Err(Error::Api {
                provider: "anthropic".to_string(),
                message,
                retryable,
            });
        }

        let messages_response: MessagesResponse = serde_json::from_str(&body)?;
        let latency = start.elapsed();

        // Extract text from content blocks
        let content = messages_response
            .content
            .iter()
            .filter(|b| b.content_type == "text")
            .filter_map(|b| b.text.clone())
            .collect::<Vec<_>>()
            .join("");

        Ok(Response {
            content,
            tokens_in: messages_response.usage.input_tokens,
            tokens_out: messages_response.usage.output_tokens,
            latency,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provider_name() {
        let provider = AnthropicProvider::new("key".into(), "claude-3-haiku".into());
        assert_eq!(provider.name(), "anthropic");
    }

    #[test]
    fn test_api_url_default() {
        let provider = AnthropicProvider::new("key".into(), "claude-3-haiku".into());
        assert_eq!(provider.api_url(), ANTHROPIC_API_URL);
    }

    #[test]
    fn test_api_url_custom() {
        let provider = AnthropicProvider::with_base_url(
            "key".into(),
            "claude-3-haiku".into(),
            "http://localhost:8080".into(),
        );
        assert_eq!(provider.api_url(), "http://localhost:8080/v1/messages");
    }

    #[test]
    fn test_messages_request_serialization() {
        let request = MessagesRequest {
            model: "claude-3-haiku".to_string(),
            messages: vec![Message {
                role: "user".to_string(),
                content: "Hello".to_string(),
            }],
            max_tokens: 1024,
            temperature: Some(0.7),
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("claude-3-haiku"));
        assert!(json.contains("Hello"));
        assert!(json.contains("temperature"));
    }

    #[test]
    fn test_messages_response_parsing() {
        let json = r#"{
            "content": [{"type": "text", "text": "Hello back!"}],
            "usage": {"input_tokens": 15, "output_tokens": 8}
        }"#;
        let response: MessagesResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.content[0].text.as_ref().unwrap(), "Hello back!");
        assert_eq!(response.usage.input_tokens, 15);
        assert_eq!(response.usage.output_tokens, 8);
    }

    #[test]
    fn test_multiple_content_blocks() {
        let json = r#"{
            "content": [
                {"type": "text", "text": "Part 1"},
                {"type": "text", "text": " Part 2"}
            ],
            "usage": {"input_tokens": 10, "output_tokens": 20}
        }"#;
        let response: MessagesResponse = serde_json::from_str(json).unwrap();
        let text: String = response
            .content
            .iter()
            .filter(|b| b.content_type == "text")
            .filter_map(|b| b.text.clone())
            .collect();
        assert_eq!(text, "Part 1 Part 2");
    }

    #[test]
    fn test_error_response_parsing() {
        let json = r#"{
            "error": {
                "type": "rate_limit_error",
                "message": "Rate limit exceeded"
            }
        }"#;
        let response: ErrorResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.error.error_type, "rate_limit_error");
        assert_eq!(response.error.message, "Rate limit exceeded");
    }

    #[test]
    fn test_temperature_optional_none() {
        let request = MessagesRequest {
            model: "claude-3-haiku".to_string(),
            messages: vec![],
            max_tokens: 100,
            temperature: None,
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(!json.contains("temperature"));
    }
}
