//! Cost tracking during execution

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use super::pricing::Pricing;
use crate::types::Response;

/// Thread-safe cost tracker
pub struct CostTracker {
    total_input_tokens: AtomicU32,
    total_output_tokens: AtomicU32,
    total_requests: AtomicU32,
    total_latency_ms: AtomicU64,
    /// Cost stored as micro-dollars (millionths of a dollar) for atomic ops
    total_cost_micros: AtomicU64,
}

impl CostTracker {
    /// Create a new cost tracker
    pub fn new() -> Self {
        Self {
            total_input_tokens: AtomicU32::new(0),
            total_output_tokens: AtomicU32::new(0),
            total_requests: AtomicU32::new(0),
            total_latency_ms: AtomicU64::new(0),
            total_cost_micros: AtomicU64::new(0),
        }
    }

    /// Add a response to the tracker
    pub fn add(&self, response: &Response, pricing: &Pricing) {
        self.total_input_tokens
            .fetch_add(response.tokens_in, Ordering::Relaxed);
        self.total_output_tokens
            .fetch_add(response.tokens_out, Ordering::Relaxed);
        self.total_requests.fetch_add(1, Ordering::Relaxed);
        self.total_latency_ms
            .fetch_add(response.latency.as_millis() as u64, Ordering::Relaxed);

        let cost = Self::cost_for_response(response, pricing);
        let cost_micros = (cost * 1_000_000.0) as u64;
        self.total_cost_micros
            .fetch_add(cost_micros, Ordering::Relaxed);
    }

    /// Calculate cost for a single response
    pub fn cost_for_response(response: &Response, pricing: &Pricing) -> f64 {
        pricing.calculate(response.tokens_in, response.tokens_out)
    }

    /// Get a summary of tracked costs
    pub fn summary(&self) -> CostSummary {
        let cost_micros = self.total_cost_micros.load(Ordering::Relaxed);
        CostSummary {
            total_cost_usd: cost_micros as f64 / 1_000_000.0,
            input_tokens: self.total_input_tokens.load(Ordering::Relaxed),
            output_tokens: self.total_output_tokens.load(Ordering::Relaxed),
            requests: self.total_requests.load(Ordering::Relaxed),
            total_latency: Duration::from_millis(self.total_latency_ms.load(Ordering::Relaxed)),
        }
    }

    /// Reset all counters
    pub fn reset(&self) {
        self.total_input_tokens.store(0, Ordering::Relaxed);
        self.total_output_tokens.store(0, Ordering::Relaxed);
        self.total_requests.store(0, Ordering::Relaxed);
        self.total_latency_ms.store(0, Ordering::Relaxed);
        self.total_cost_micros.store(0, Ordering::Relaxed);
    }
}

impl Default for CostTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// Summary of tracked costs
#[derive(Debug, Clone)]
pub struct CostSummary {
    pub total_cost_usd: f64,
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub requests: u32,
    pub total_latency: Duration,
}

impl CostSummary {
    /// Average latency per request
    pub fn avg_latency(&self) -> Duration {
        if self.requests == 0 {
            Duration::ZERO
        } else {
            self.total_latency / self.requests
        }
    }

    /// Total tokens (input + output)
    pub fn total_tokens(&self) -> u32 {
        self.input_tokens + self.output_tokens
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cost::pricing;

    #[test]
    fn test_tracker_starts_zero() {
        let tracker = CostTracker::new();
        let summary = tracker.summary();
        assert_eq!(summary.total_cost_usd, 0.0);
        assert_eq!(summary.requests, 0);
        assert_eq!(summary.input_tokens, 0);
        assert_eq!(summary.output_tokens, 0);
    }

    #[test]
    fn test_tracker_accumulates() {
        let tracker = CostTracker::new();
        let pricing = pricing::get_pricing("openai", "gpt-4o-mini").unwrap();

        let response = Response {
            content: "test".into(),
            tokens_in: 100,
            tokens_out: 50,
            latency: Duration::from_millis(500),
        };

        tracker.add(&response, &pricing);
        tracker.add(&response, &pricing);

        let summary = tracker.summary();
        assert_eq!(summary.requests, 2);
        assert_eq!(summary.input_tokens, 200);
        assert_eq!(summary.output_tokens, 100);
        assert!(summary.total_cost_usd > 0.0);
    }

    #[test]
    fn test_cost_calculation() {
        let pricing = pricing::get_pricing("openai", "gpt-4o-mini").unwrap();
        let response = Response {
            content: String::new(),
            tokens_in: 1_000_000,
            tokens_out: 1_000_000,
            latency: Duration::from_secs(1),
        };

        let cost = CostTracker::cost_for_response(&response, &pricing);
        // 1M input * $0.15/M + 1M output * $0.60/M = $0.75
        assert!((cost - 0.75).abs() < 0.001);
    }

    #[test]
    fn test_reset() {
        let tracker = CostTracker::new();
        let pricing = pricing::get_pricing("openai", "gpt-4o-mini").unwrap();

        let response = Response {
            content: "test".into(),
            tokens_in: 100,
            tokens_out: 50,
            latency: Duration::from_millis(500),
        };

        tracker.add(&response, &pricing);
        assert!(tracker.summary().requests > 0);

        tracker.reset();
        assert_eq!(tracker.summary().requests, 0);
    }

    #[test]
    fn test_avg_latency() {
        let tracker = CostTracker::new();
        let pricing = pricing::get_pricing("openai", "gpt-4o-mini").unwrap();

        tracker.add(
            &Response {
                content: String::new(),
                tokens_in: 10,
                tokens_out: 10,
                latency: Duration::from_millis(100),
            },
            &pricing,
        );

        tracker.add(
            &Response {
                content: String::new(),
                tokens_in: 10,
                tokens_out: 10,
                latency: Duration::from_millis(300),
            },
            &pricing,
        );

        let summary = tracker.summary();
        assert_eq!(summary.avg_latency(), Duration::from_millis(200));
    }

    #[test]
    fn test_total_tokens() {
        let summary = CostSummary {
            total_cost_usd: 0.0,
            input_tokens: 100,
            output_tokens: 50,
            requests: 1,
            total_latency: Duration::ZERO,
        };
        assert_eq!(summary.total_tokens(), 150);
    }

    #[test]
    fn test_thread_safety() {
        use std::sync::Arc;
        use std::thread;

        let tracker = Arc::new(CostTracker::new());
        let pricing = pricing::get_pricing("openai", "gpt-4o-mini").unwrap();

        let mut handles = vec![];
        for _ in 0..10 {
            let tracker = Arc::clone(&tracker);
            let handle = thread::spawn(move || {
                for _ in 0..100 {
                    tracker.add(
                        &Response {
                            content: String::new(),
                            tokens_in: 1,
                            tokens_out: 1,
                            latency: Duration::from_millis(1),
                        },
                        &pricing,
                    );
                }
            });
            handles.push(handle);
        }

        for handle in handles {
            handle.join().unwrap();
        }

        let summary = tracker.summary();
        assert_eq!(summary.requests, 1000);
    }
}
