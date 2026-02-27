//! Integration tests for cost estimation

use promptfoo_lite::cost::estimator::Estimator;
use promptfoo_lite::cost::pricing;

#[test]
fn test_full_estimation_flow() {
    let estimator = Estimator::new();

    let prompts = vec![
        "What is the capital of France? Please provide a detailed answer.".to_string(),
        "Explain quantum computing in simple terms.".to_string(),
        "Write a haiku about programming.".to_string(),
    ];

    let batch = estimator.estimate_batch(&prompts, "gpt-4o-mini", 500);

    assert_eq!(batch.count, 3);
    assert!(batch.total_input_tokens > 0);
    assert_eq!(batch.total_estimated_output_tokens, 1500); // 500 * 3
    assert!(batch.total_min_cost > 0.0);
    assert!(batch.total_max_cost > batch.total_min_cost);
}

#[test]
fn test_token_counting_accuracy() {
    let estimator = Estimator::new();

    // Known token counts for cl100k_base
    let simple = estimator.count_tokens("Hello");
    let longer = estimator.count_tokens("Hello, how are you doing today?");

    assert!(simple > 0);
    assert!(longer > simple);
}

#[test]
fn test_pricing_lookup() {
    // Test that we can look up pricing for common models
    assert!(pricing::get_pricing("openai", "gpt-4o-mini").is_some());
    assert!(pricing::get_pricing("anthropic", "claude-3-haiku").is_some());
    assert!(pricing::get_pricing("ollama", "llama3").is_some()); // Wildcard match
}

#[test]
fn test_pricing_calculation() {
    let p = pricing::get_pricing("openai", "gpt-4o-mini").unwrap();

    // 1000 input tokens, 500 output tokens
    let cost = p.calculate(1000, 500);

    // gpt-4o-mini: $0.15/1M input, $0.60/1M output
    // Expected: (1000/1M * 0.15) + (500/1M * 0.60) = 0.00015 + 0.0003 = 0.00045
    assert!((cost - 0.00045).abs() < 0.0001);
}

#[test]
fn test_model_list_not_empty() {
    let models = pricing::list_models();
    assert!(!models.is_empty());
    assert!(models.len() >= 10); // We have at least 10 models defined
}
