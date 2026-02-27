//! Prompt executor with retry and cost tracking

use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;

use crate::cost::pricing;
use crate::cost::tracker::CostTracker;
use crate::error::{Error, Result};
use crate::provider::Provider;
use crate::types::{RequestConfig, Response};

/// Configuration for the executor
#[derive(Debug, Clone)]
pub struct ExecutorConfig {
    /// Maximum number of retries for retryable errors
    pub max_retries: u32,
    /// Base delay for exponential backoff
    pub retry_delay: Duration,
    /// Maximum delay between retries
    pub max_retry_delay: Duration,
}

impl Default for ExecutorConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            retry_delay: Duration::from_secs(1),
            max_retry_delay: Duration::from_secs(30),
        }
    }
}

/// Executes prompts against providers with retry and cost tracking
pub struct Executor {
    config: ExecutorConfig,
    cost_tracker: Option<Arc<CostTracker>>,
}

impl Executor {
    /// Create a new executor with default config
    pub fn new() -> Self {
        Self {
            config: ExecutorConfig::default(),
            cost_tracker: None,
        }
    }

    /// Create with custom config
    pub fn with_config(config: ExecutorConfig) -> Self {
        Self {
            config,
            cost_tracker: None,
        }
    }

    /// Attach a cost tracker
    pub fn with_cost_tracker(mut self, tracker: Arc<CostTracker>) -> Self {
        self.cost_tracker = Some(tracker);
        self
    }

    /// Execute a prompt against a provider
    pub async fn execute(
        &self,
        provider: &dyn Provider,
        model: &str,
        prompt: &str,
        request_config: &RequestConfig,
    ) -> Result<Response> {
        let mut last_error: Option<Error> = None;
        let mut attempt = 0;

        while attempt <= self.config.max_retries {
            match provider.complete(prompt, request_config).await {
                Ok(response) => {
                    // Track cost if tracker is attached
                    if let Some(tracker) = &self.cost_tracker {
                        if let Some(pricing) = pricing::get_pricing(provider.name(), model) {
                            tracker.add(&response, &pricing);
                        }
                    }
                    return Ok(response);
                }
                Err(e) => {
                    if e.is_retryable() && attempt < self.config.max_retries {
                        let delay = self.calculate_delay(attempt);
                        sleep(delay).await;
                        attempt += 1;
                        last_error = Some(e);
                    } else {
                        return Err(e);
                    }
                }
            }
        }

        Err(last_error.unwrap_or_else(|| Error::Api {
            provider: provider.name().to_string(),
            message: "Max retries exceeded".to_string(),
            retryable: false,
        }))
    }

    fn calculate_delay(&self, attempt: u32) -> Duration {
        let base = self.config.retry_delay.as_millis() as u64;
        let delay_ms = base * 2u64.pow(attempt);
        let capped = delay_ms.min(self.config.max_retry_delay.as_millis() as u64);
        Duration::from_millis(capped)
    }
}

impl Default for Executor {
    fn default() -> Self {
        Self::new()
    }
}

/// Result of executing a prompt with metadata
#[derive(Debug, Clone)]
pub struct ExecutionResult {
    pub response: Response,
    pub prompt: String,
    pub model: String,
    pub provider: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Instant;

    /// Mock response type - either success or error info
    #[derive(Clone)]
    enum MockResponse {
        Success(String),
        RetryableError,
        NonRetryableError,
    }

    struct MockProvider {
        name: String,
        responses: Vec<MockResponse>,
        call_count: AtomicU32,
    }

    impl MockProvider {
        fn new(name: &str, responses: Vec<MockResponse>) -> Self {
            Self {
                name: name.to_string(),
                responses,
                call_count: AtomicU32::new(0),
            }
        }

        fn calls(&self) -> u32 {
            self.call_count.load(Ordering::SeqCst)
        }
    }

    #[async_trait]
    impl Provider for MockProvider {
        fn name(&self) -> &str {
            &self.name
        }

        async fn complete(&self, _prompt: &str, _config: &RequestConfig) -> Result<Response> {
            let idx = self.call_count.fetch_add(1, Ordering::SeqCst) as usize;
            if idx < self.responses.len() {
                match &self.responses[idx] {
                    MockResponse::Success(content) => Ok(Response {
                        content: content.clone(),
                        tokens_in: 10,
                        tokens_out: 5,
                        latency: Duration::from_millis(100),
                    }),
                    MockResponse::RetryableError => Err(Error::Api {
                        provider: self.name.clone(),
                        message: "Rate limit".to_string(),
                        retryable: true,
                    }),
                    MockResponse::NonRetryableError => Err(Error::Api {
                        provider: self.name.clone(),
                        message: "Bad request".to_string(),
                        retryable: false,
                    }),
                }
            } else {
                Err(Error::Api {
                    provider: self.name.clone(),
                    message: "No more responses".to_string(),
                    retryable: false,
                })
            }
        }
    }

    fn ok_response(content: &str) -> MockResponse {
        MockResponse::Success(content.to_string())
    }

    fn retryable_error() -> MockResponse {
        MockResponse::RetryableError
    }

    fn non_retryable_error() -> MockResponse {
        MockResponse::NonRetryableError
    }

    #[tokio::test]
    async fn test_execute_success() {
        let provider = MockProvider::new("test", vec![ok_response("Hello")]);
        let executor = Executor::new();

        let result = executor
            .execute(&provider, "model", "Hi", &RequestConfig::default())
            .await;

        assert!(result.is_ok());
        assert_eq!(result.unwrap().content, "Hello");
        assert_eq!(provider.calls(), 1);
    }

    #[tokio::test]
    async fn test_execute_non_retryable_error() {
        let provider = MockProvider::new("test", vec![non_retryable_error()]);
        let executor = Executor::new();

        let result = executor
            .execute(&provider, "model", "Hi", &RequestConfig::default())
            .await;

        assert!(result.is_err());
        assert_eq!(provider.calls(), 1); // No retries
    }

    #[tokio::test]
    async fn test_execute_retry_then_success() {
        let provider = MockProvider::new(
            "test",
            vec![retryable_error(), retryable_error(), ok_response("Success")],
        );

        let config = ExecutorConfig {
            max_retries: 3,
            retry_delay: Duration::from_millis(10),
            max_retry_delay: Duration::from_millis(50),
        };
        let executor = Executor::with_config(config);

        let result = executor
            .execute(&provider, "model", "Hi", &RequestConfig::default())
            .await;

        assert!(result.is_ok());
        assert_eq!(result.unwrap().content, "Success");
        assert_eq!(provider.calls(), 3);
    }

    #[tokio::test]
    async fn test_execute_max_retries_exceeded() {
        let provider = MockProvider::new(
            "test",
            vec![
                retryable_error(),
                retryable_error(),
                retryable_error(),
                retryable_error(),
            ],
        );

        let config = ExecutorConfig {
            max_retries: 2,
            retry_delay: Duration::from_millis(10),
            max_retry_delay: Duration::from_millis(50),
        };
        let executor = Executor::with_config(config);

        let result = executor
            .execute(&provider, "model", "Hi", &RequestConfig::default())
            .await;

        assert!(result.is_err());
        assert_eq!(provider.calls(), 3); // Initial + 2 retries
    }

    #[test]
    fn test_calculate_delay_exponential() {
        let config = ExecutorConfig {
            max_retries: 5,
            retry_delay: Duration::from_millis(100),
            max_retry_delay: Duration::from_secs(10),
        };
        let executor = Executor::with_config(config);

        assert_eq!(executor.calculate_delay(0), Duration::from_millis(100));
        assert_eq!(executor.calculate_delay(1), Duration::from_millis(200));
        assert_eq!(executor.calculate_delay(2), Duration::from_millis(400));
        assert_eq!(executor.calculate_delay(3), Duration::from_millis(800));
    }

    #[test]
    fn test_calculate_delay_capped() {
        let config = ExecutorConfig {
            max_retries: 5,
            retry_delay: Duration::from_secs(1),
            max_retry_delay: Duration::from_secs(5),
        };
        let executor = Executor::with_config(config);

        assert_eq!(executor.calculate_delay(10), Duration::from_secs(5)); // Capped
    }

    #[tokio::test]
    async fn test_execute_with_cost_tracking() {
        let provider = MockProvider::new("openai", vec![ok_response("Hello")]);
        let tracker = Arc::new(CostTracker::new());
        let executor = Executor::new().with_cost_tracker(tracker.clone());

        let result = executor
            .execute(&provider, "gpt-4o-mini", "Hi", &RequestConfig::default())
            .await;

        assert!(result.is_ok());
        let summary = tracker.summary();
        assert_eq!(summary.requests, 1);
        assert!(summary.total_cost_usd > 0.0);
    }

    #[test]
    fn test_executor_default() {
        let executor = Executor::default();
        assert_eq!(executor.config.max_retries, 3);
    }

    #[tokio::test]
    async fn test_retry_timing() {
        let provider = MockProvider::new("test", vec![retryable_error(), ok_response("Done")]);

        let config = ExecutorConfig {
            max_retries: 1,
            retry_delay: Duration::from_millis(100),
            max_retry_delay: Duration::from_secs(1),
        };
        let executor = Executor::with_config(config);

        let start = Instant::now();
        let result = executor
            .execute(&provider, "model", "Hi", &RequestConfig::default())
            .await;

        assert!(result.is_ok());
        assert!(start.elapsed() >= Duration::from_millis(100));
    }
}
