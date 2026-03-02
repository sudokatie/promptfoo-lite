//! Integration tests for compare functionality

use std::collections::HashMap;
use std::time::Duration;

use promptfoo_lite::cases::types::TestCase;
use promptfoo_lite::runner::compare::{
    format_json, format_markdown, format_text, CompareConfig, CompareResult,
};

fn sample_results() -> Vec<CompareResult> {
    vec![
        CompareResult {
            test_case: Some("Test 1".into()),
            prompt_a: "What is 2+2?".into(),
            prompt_b: "Calculate 2+2".into(),
            response_a: "The answer is 4.".into(),
            response_b: "2+2 equals 4.".into(),
            tokens_a: (15, 8),
            tokens_b: (12, 7),
            latency_a: Duration::from_millis(150),
            latency_b: Duration::from_millis(120),
            cost_a: 0.00012,
            cost_b: 0.0001,
            judge_score: None,
        },
        CompareResult {
            test_case: Some("Test 2".into()),
            prompt_a: "What is 3+3?".into(),
            prompt_b: "Calculate 3+3".into(),
            response_a: "6".into(),
            response_b: "The sum is 6.".into(),
            tokens_a: (15, 3),
            tokens_b: (12, 8),
            latency_a: Duration::from_millis(100),
            latency_b: Duration::from_millis(140),
            cost_a: 0.00008,
            cost_b: 0.00011,
            judge_score: None,
        },
    ]
}

#[test]
fn test_full_text_output() {
    let results = sample_results();
    let output = format_text(&results, "prompt_a.txt", "prompt_b.txt", false);

    assert!(output.contains("Test 1"));
    assert!(output.contains("Test 2"));
    assert!(output.contains("The answer is 4"));
    assert!(output.contains("Summary"));
    assert!(output.contains("Total runs: 2"));
}

#[test]
fn test_full_json_output() {
    let results = sample_results();
    let json = format_json(&results, "prompt_a.txt", "prompt_b.txt").unwrap();

    // Parse and verify structure
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["total_runs"], 2);
    assert!(parsed["prompt_a"]["name"]
        .as_str()
        .unwrap()
        .contains("prompt_a"));
    assert!(parsed["results"].as_array().unwrap().len() == 2);
}

#[test]
fn test_full_markdown_output() {
    let results = sample_results();
    let md = format_markdown(&results, "prompt_a.txt", "prompt_b.txt", "gpt-4o-mini");

    assert!(md.contains("# Prompt Comparison Report"));
    assert!(md.contains("gpt-4o-mini"));
    assert!(md.contains("| Metric |"));
    assert!(md.contains("Run 1"));
    assert!(md.contains("Run 2"));
}

#[test]
fn test_compare_config_defaults() {
    let config = CompareConfig::default();
    assert_eq!(config.model, "gpt-4o-mini");
    assert_eq!(config.temperature, 0.7);
    assert_eq!(config.max_tokens, 1024);
    assert!(config.stream);
    assert!(config.show_color);
}

#[test]
fn test_empty_results() {
    let results: Vec<CompareResult> = vec![];
    let output = format_text(&results, "a.txt", "b.txt", false);
    assert!(output.contains("Total runs: 0"));
}

#[test]
fn test_json_cost_aggregation() {
    let results = sample_results();
    let json = format_json(&results, "a", "b").unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

    let cost_a = parsed["prompt_a"]["total_cost_usd"].as_f64().unwrap();
    let cost_b = parsed["prompt_b"]["total_cost_usd"].as_f64().unwrap();

    // Should be sum of individual costs
    assert!((cost_a - 0.0002).abs() < 0.0001); // 0.00012 + 0.00008
    assert!((cost_b - 0.00021).abs() < 0.0001); // 0.0001 + 0.00011
}
