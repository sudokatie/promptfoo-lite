//! Anthropic provider implementation

use async_trait::async_trait;
use futures::StreamExt;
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
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    stream: bool,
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

// Streaming response types
#[derive(Deserialize)]
struct StreamEvent {
    #[serde(rename = "type")]
    event_type: String,
    message: Option<StreamMessage>,
    delta: Option<StreamDelta>,
    usage: Option<StreamUsage>,
}

#[derive(Deserialize)]
struct StreamMessage {
    usage: Option<StreamUsage>,
}

#[derive(Deserialize)]
struct StreamDelta {
    #[serde(rename = "type")]
    delta_type: Option<String>,
    text: Option<String>,
}

#[derive(Deserialize)]
struct StreamUsage {
    input_tokens: Option<u32>,
    output_tokens: Option<u32>,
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
            stream: config.stream,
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

        if !status.is_success() {
            let body = response.text().await?;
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

        if config.stream {
            // Handle streaming response
            let mut content = String::new();
            let mut tokens_in = 0u32;
            let mut tokens_out = 0u32;
            
            let mut stream = response.bytes_stream();
            let mut buffer = String::new();
            
            while let Some(chunk) = stream.next().await {
                let chunk = chunk?;
                buffer.push_str(&String::from_utf8_lossy(&chunk));
                
                // Process complete SSE lines
                while let Some(idx) = buffer.find("\n\n") {
                    let line = buffer[..idx].to_string();
                    buffer = buffer[idx + 2..].to_string();
                    
                    // Parse SSE event and data lines
                    let mut event_type = String::new();
                    let mut data = String::new();
                    
                    for l in line.lines() {
                        if let Some(ev) = l.strip_prefix("event: ") {
                            event_type = ev.to_string();
                        } else if let Some(d) = l.strip_prefix("data: ") {
                            data = d.to_string();
                        }
                    }
                    
                    if !data.is_empty() {
                        if let Ok(event) = serde_json::from_str::<StreamEvent>(&data) {
                            match event_type.as_str() {
                                "message_start" => {
                                    if let Some(msg) = event.message {
                                        if let Some(usage) = msg.usage {
                                            if let Some(t) = usage.input_tokens {
                                                tokens_in = t;
                                            }
                                        }
                                    }
                                }
                                "content_block_delta" => {
                                    if let Some(delta) = event.delta {
                                        if let Some(text) = delta.text {
                                            content.push_str(&text);
                                        }
                                    }
                                }
                                "message_delta" => {
                                    if let Some(usage) = event.usage {
                                        if let Some(t) = usage.output_tokens {
                                            tokens_out = t;
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            
            let latency = start.elapsed();
            
            // Estimate tokens if not provided
            if tokens_in == 0 {
                tokens_in = (prompt.len() / 4) as u32;
            }
            if tokens_out == 0 {
                tokens_out = (content.len() / 4) as u32;
            }
            
            Ok(Response {
                content,
                tokens_in,
                tokens_out,
                latency,
            })
        } else {
            // Non-streaming response
            let body = response.text().await?;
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
            stream: false,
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
            stream: false,
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(!json.contains("temperature"));
    }
}
