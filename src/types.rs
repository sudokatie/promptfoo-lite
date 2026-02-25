//! Core types used across the application

use std::time::Duration;

/// Cost breakdown for a request
#[derive(Debug, Clone, Default)]
pub struct Cost {
    pub usd: f64,
    pub input_tokens: u32,
    pub output_tokens: u32,
}

/// Response from a model provider
#[derive(Debug, Clone)]
pub struct Response {
    pub content: String,
    pub tokens_in: u32,
    pub tokens_out: u32,
    pub latency: Duration,
}

/// Configuration for model requests
#[derive(Debug, Clone)]
pub struct RequestConfig {
    pub temperature: f32,
    pub max_tokens: u32,
    pub timeout: Duration,
    pub stream: bool,
}

impl Default for RequestConfig {
    fn default() -> Self {
        Self {
            temperature: 0.7,
            max_tokens: 1024,
            timeout: Duration::from_secs(60),
            stream: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_request_config_default() {
        let config = RequestConfig::default();
        assert_eq!(config.temperature, 0.7);
        assert_eq!(config.max_tokens, 1024);
        assert_eq!(config.timeout.as_secs(), 60);
        assert!(config.stream);
    }

    #[test]
    fn test_cost_default() {
        let cost = Cost::default();
        assert_eq!(cost.usd, 0.0);
        assert_eq!(cost.input_tokens, 0);
        assert_eq!(cost.output_tokens, 0);
    }
}
