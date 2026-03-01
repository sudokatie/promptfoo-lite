//! OpenAI provider implementation

use async_trait::async_trait;
use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Instant;

use super::Provider;
use crate::error::{Error, Result};
use crate::types::{RequestConfig, Response};

const OPENAI_API_URL: &str = "https://api.openai.com/v1/chat/completions";

/// OpenAI API provider
pub struct OpenAiProvider {
    api_key: String,
    model: String,
    client: Client,
    base_url: Option<String>,
}

impl OpenAiProvider {
    /// Create a new OpenAI provider
    pub fn new(api_key: String, model: String) -> Self {
        Self {
            api_key,
            model,
            client: Client::new(),
            base_url: None,
        }
    }

    /// Create with custom base URL (for testing or proxies)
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
            .map(|url| format!("{}/v1/chat/completions", url.trim_end_matches('/')))
            .unwrap_or_else(|| OPENAI_API_URL.to_string())
    }
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<Message>,
    temperature: f32,
    max_tokens: u32,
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
    code: Option<String>,
}

#[derive(Deserialize)]
struct StreamChoice {
    delta: StreamDelta,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct StreamDelta {
    content: Option<String>,
}

#[derive(Deserialize)]
struct StreamResponse {
    choices: Vec<StreamChoice>,
    usage: Option<Usage>,
}

#[async_trait]
impl Provider for OpenAiProvider {
    fn name(&self) -> &str {
        "openai"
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
                provider: "openai".to_string(),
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
                    
                    // Parse SSE data line
                    if let Some(data) = line.strip_prefix("data: ") {
                        if data.trim() == "[DONE]" {
                            continue;
                        }
                        
                        if let Ok(stream_resp) = serde_json::from_str::<StreamResponse>(data) {
                            for choice in stream_resp.choices {
                                if let Some(text) = choice.delta.content {
                                    content.push_str(&text);
                                }
                            }
                            // Get usage if present (usually in final chunk)
                            if let Some(usage) = stream_resp.usage {
                                tokens_in = usage.prompt_tokens;
                                tokens_out = usage.completion_tokens;
                            }
                        }
                    }
                }
            }
            
            let latency = start.elapsed();
            
            // Estimate tokens if not provided in stream
            if tokens_in == 0 {
                tokens_in = (prompt.len() / 4) as u32; // rough estimate
            }
            if tokens_out == 0 {
                tokens_out = (content.len() / 4) as u32; // rough estimate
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
        let provider = OpenAiProvider::new("key".into(), "gpt-4o".into());
        assert_eq!(provider.name(), "openai");
    }

    #[test]
    fn test_api_url_default() {
        let provider = OpenAiProvider::new("key".into(), "gpt-4o".into());
        assert_eq!(provider.api_url(), OPENAI_API_URL);
    }

    #[test]
    fn test_api_url_custom() {
        let provider =
            OpenAiProvider::with_base_url("key".into(), "gpt-4o".into(), "http://localhost:8080".into());
        assert_eq!(
            provider.api_url(),
            "http://localhost:8080/v1/chat/completions"
        );
    }

    #[test]
    fn test_api_url_custom_trailing_slash() {
        let provider =
            OpenAiProvider::with_base_url("key".into(), "gpt-4o".into(), "http://localhost:8080/".into());
        assert_eq!(
            provider.api_url(),
            "http://localhost:8080/v1/chat/completions"
        );
    }

    #[test]
    fn test_chat_request_serialization() {
        let request = ChatRequest {
            model: "gpt-4o".to_string(),
            messages: vec![Message {
                role: "user".to_string(),
                content: "Hello".to_string(),
            }],
            temperature: 0.7,
            max_tokens: 100,
            stream: false,
        };
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("gpt-4o"));
        assert!(json.contains("Hello"));
    }

    #[test]
    fn test_chat_response_parsing() {
        let json = r#"{
            "choices": [{"message": {"role": "assistant", "content": "Hi there!"}}],
            "usage": {"prompt_tokens": 10, "completion_tokens": 5}
        }"#;
        let response: ChatResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.choices[0].message.content, "Hi there!");
        assert_eq!(response.usage.unwrap().prompt_tokens, 10);
    }

    #[test]
    fn test_error_response_parsing() {
        let json = r#"{
            "error": {
                "message": "Rate limit exceeded",
                "type": "rate_limit_error",
                "code": "rate_limit_exceeded"
            }
        }"#;
        let response: ErrorResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.error.message, "Rate limit exceeded");
    }

    #[test]
    fn test_chat_response_without_usage() {
        let json = r#"{
            "choices": [{"message": {"role": "assistant", "content": "Hello"}}]
        }"#;
        let response: ChatResponse = serde_json::from_str(json).unwrap();
        assert!(response.usage.is_none());
    }
}
