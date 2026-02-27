//! JSON output formatter

use serde::Serialize;
use std::io::{self, Write};
use std::time::Duration;

/// JSON-serializable comparison result
#[derive(Debug, Clone, Serialize)]
pub struct JsonComparisonResult {
    pub test_case: Option<String>,
    pub prompt_a: PromptResult,
    pub prompt_b: PromptResult,
}

/// Result for a single prompt
#[derive(Debug, Clone, Serialize)]
pub struct PromptResult {
    pub prompt: String,
    pub response: String,
    pub tokens_in: u32,
    pub tokens_out: u32,
    pub latency_ms: u64,
    pub cost_usd: f64,
}

/// JSON-serializable summary
#[derive(Debug, Clone, Serialize)]
pub struct JsonSummary {
    pub total_runs: usize,
    pub prompt_a: SummaryStats,
    pub prompt_b: SummaryStats,
    pub results: Vec<JsonComparisonResult>,
}

/// Summary statistics for a prompt
#[derive(Debug, Clone, Serialize)]
pub struct SummaryStats {
    pub name: String,
    pub total_cost_usd: f64,
    pub avg_latency_ms: u64,
    pub total_tokens_in: u32,
    pub total_tokens_out: u32,
}

/// JSON output formatter
pub struct JsonFormatter {
    pretty: bool,
}

impl JsonFormatter {
    /// Create a new JSON formatter
    pub fn new() -> Self {
        Self { pretty: true }
    }

    /// Create with compact (non-pretty) output
    pub fn compact() -> Self {
        Self { pretty: false }
    }

    /// Format comparison results as JSON string
    pub fn format_results(&self, summary: &JsonSummary) -> Result<String, serde_json::Error> {
        if self.pretty {
            serde_json::to_string_pretty(summary)
        } else {
            serde_json::to_string(summary)
        }
    }

    /// Write results to stdout
    pub fn write_results(&self, summary: &JsonSummary) -> io::Result<()> {
        let json = self
            .format_results(summary)
            .map_err(|e| io::Error::other(e))?;
        io::stdout().write_all(json.as_bytes())?;
        io::stdout().write_all(b"\n")
    }

    /// Create a comparison result from raw data
    pub fn create_result(
        test_case: Option<String>,
        prompt_a: &str,
        response_a: &str,
        tokens_a: (u32, u32),
        latency_a: Duration,
        cost_a: f64,
        prompt_b: &str,
        response_b: &str,
        tokens_b: (u32, u32),
        latency_b: Duration,
        cost_b: f64,
    ) -> JsonComparisonResult {
        JsonComparisonResult {
            test_case,
            prompt_a: PromptResult {
                prompt: prompt_a.to_string(),
                response: response_a.to_string(),
                tokens_in: tokens_a.0,
                tokens_out: tokens_a.1,
                latency_ms: latency_a.as_millis() as u64,
                cost_usd: cost_a,
            },
            prompt_b: PromptResult {
                prompt: prompt_b.to_string(),
                response: response_b.to_string(),
                tokens_in: tokens_b.0,
                tokens_out: tokens_b.1,
                latency_ms: latency_b.as_millis() as u64,
                cost_usd: cost_b,
            },
        }
    }
}

impl Default for JsonFormatter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_json_comparison_serialization() {
        let result = JsonComparisonResult {
            test_case: Some("test1".into()),
            prompt_a: PromptResult {
                prompt: "Hello".into(),
                response: "Hi there!".into(),
                tokens_in: 10,
                tokens_out: 5,
                latency_ms: 100,
                cost_usd: 0.001,
            },
            prompt_b: PromptResult {
                prompt: "Hello".into(),
                response: "Hello!".into(),
                tokens_in: 10,
                tokens_out: 3,
                latency_ms: 80,
                cost_usd: 0.0008,
            },
        };

        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("test1"));
        assert!(json.contains("Hi there!"));
    }

    #[test]
    fn test_json_summary_serialization() {
        let summary = JsonSummary {
            total_runs: 2,
            prompt_a: SummaryStats {
                name: "prompt_a.txt".into(),
                total_cost_usd: 0.01,
                avg_latency_ms: 100,
                total_tokens_in: 20,
                total_tokens_out: 10,
            },
            prompt_b: SummaryStats {
                name: "prompt_b.txt".into(),
                total_cost_usd: 0.008,
                avg_latency_ms: 80,
                total_tokens_in: 18,
                total_tokens_out: 8,
            },
            results: vec![],
        };

        let json = serde_json::to_string(&summary).unwrap();
        assert!(json.contains("total_runs"));
        assert!(json.contains("prompt_a.txt"));
    }

    #[test]
    fn test_formatter_pretty() {
        let formatter = JsonFormatter::new();
        let summary = JsonSummary {
            total_runs: 1,
            prompt_a: SummaryStats {
                name: "a".into(),
                total_cost_usd: 0.0,
                avg_latency_ms: 0,
                total_tokens_in: 0,
                total_tokens_out: 0,
            },
            prompt_b: SummaryStats {
                name: "b".into(),
                total_cost_usd: 0.0,
                avg_latency_ms: 0,
                total_tokens_in: 0,
                total_tokens_out: 0,
            },
            results: vec![],
        };

        let json = formatter.format_results(&summary).unwrap();
        assert!(json.contains('\n')); // Pretty format has newlines
    }

    #[test]
    fn test_formatter_compact() {
        let formatter = JsonFormatter::compact();
        let summary = JsonSummary {
            total_runs: 1,
            prompt_a: SummaryStats {
                name: "a".into(),
                total_cost_usd: 0.0,
                avg_latency_ms: 0,
                total_tokens_in: 0,
                total_tokens_out: 0,
            },
            prompt_b: SummaryStats {
                name: "b".into(),
                total_cost_usd: 0.0,
                avg_latency_ms: 0,
                total_tokens_in: 0,
                total_tokens_out: 0,
            },
            results: vec![],
        };

        let json = formatter.format_results(&summary).unwrap();
        assert!(!json.contains("\n  ")); // Compact has no indented newlines
    }

    #[test]
    fn test_create_result_helper() {
        let result = JsonFormatter::create_result(
            Some("test".into()),
            "prompt a",
            "response a",
            (10, 5),
            Duration::from_millis(100),
            0.001,
            "prompt b",
            "response b",
            (8, 4),
            Duration::from_millis(80),
            0.0008,
        );

        assert_eq!(result.test_case, Some("test".into()));
        assert_eq!(result.prompt_a.tokens_in, 10);
        assert_eq!(result.prompt_b.latency_ms, 80);
    }

    #[test]
    fn test_result_without_test_case() {
        let result = JsonComparisonResult {
            test_case: None,
            prompt_a: PromptResult {
                prompt: "a".into(),
                response: "b".into(),
                tokens_in: 1,
                tokens_out: 1,
                latency_ms: 1,
                cost_usd: 0.0,
            },
            prompt_b: PromptResult {
                prompt: "a".into(),
                response: "b".into(),
                tokens_in: 1,
                tokens_out: 1,
                latency_ms: 1,
                cost_usd: 0.0,
            },
        };

        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("null") || json.contains("test_case\":null"));
    }
}
