//! Cost estimation without API calls

use tiktoken_rs::cl100k_base;

use super::pricing::{self, Pricing};

/// Estimated cost for a prompt
#[derive(Debug, Clone)]
pub struct CostEstimate {
    /// Model used
    pub model: String,
    /// Estimated input tokens
    pub input_tokens: u32,
    /// Estimated output tokens (based on max_tokens)
    pub estimated_output_tokens: u32,
    /// Minimum cost (input only)
    pub min_cost: f64,
    /// Maximum cost (input + max output)
    pub max_cost: f64,
    /// Pricing info used
    pub pricing: Option<Pricing>,
}

/// Cost estimator
pub struct Estimator {
    tokenizer: tiktoken_rs::CoreBPE,
}

impl Estimator {
    /// Create a new estimator
    pub fn new() -> Self {
        Self {
            tokenizer: cl100k_base().expect("Failed to load cl100k tokenizer"),
        }
    }

    /// Count tokens in text
    pub fn count_tokens(&self, text: &str) -> u32 {
        self.tokenizer.encode_with_special_tokens(text).len() as u32
    }

    /// Estimate cost for a prompt
    pub fn estimate(
        &self,
        prompt: &str,
        model: &str,
        max_output_tokens: u32,
    ) -> CostEstimate {
        let input_tokens = self.count_tokens(prompt);
        let pricing = pricing::get_pricing_for_model(model);

        let (min_cost, max_cost) = if let Some(ref p) = pricing {
            let min = p.calculate(input_tokens, 0);
            let max = p.calculate(input_tokens, max_output_tokens);
            (min, max)
        } else {
            (0.0, 0.0)
        };

        CostEstimate {
            model: model.to_string(),
            input_tokens,
            estimated_output_tokens: max_output_tokens,
            min_cost,
            max_cost,
            pricing,
        }
    }

    /// Estimate cost for multiple test cases
    pub fn estimate_batch(
        &self,
        prompts: &[String],
        model: &str,
        max_output_tokens: u32,
    ) -> BatchEstimate {
        let mut total_input_tokens = 0u32;
        let estimates: Vec<_> = prompts
            .iter()
            .map(|p| {
                let est = self.estimate(p, model, max_output_tokens);
                total_input_tokens += est.input_tokens;
                est
            })
            .collect();

        let pricing = pricing::get_pricing_for_model(model);
        let total_output_tokens = max_output_tokens * prompts.len() as u32;

        let (total_min, total_max) = if let Some(ref p) = pricing {
            let min = p.calculate(total_input_tokens, 0);
            let max = p.calculate(total_input_tokens, total_output_tokens);
            (min, max)
        } else {
            (0.0, 0.0)
        };

        BatchEstimate {
            count: prompts.len(),
            total_input_tokens,
            total_estimated_output_tokens: total_output_tokens,
            total_min_cost: total_min,
            total_max_cost: total_max,
            estimates,
        }
    }
}

impl Default for Estimator {
    fn default() -> Self {
        Self::new()
    }
}

/// Batch estimation result
#[derive(Debug, Clone)]
pub struct BatchEstimate {
    /// Number of prompts
    pub count: usize,
    /// Total input tokens
    pub total_input_tokens: u32,
    /// Total estimated output tokens
    pub total_estimated_output_tokens: u32,
    /// Total minimum cost
    pub total_min_cost: f64,
    /// Total maximum cost
    pub total_max_cost: f64,
    /// Individual estimates
    pub estimates: Vec<CostEstimate>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_count_tokens() {
        let estimator = Estimator::new();
        let tokens = estimator.count_tokens("Hello, world!");
        assert!(tokens > 0);
        assert!(tokens < 10);
    }

    #[test]
    fn test_count_tokens_longer() {
        let estimator = Estimator::new();
        let short = estimator.count_tokens("Hi");
        let long = estimator.count_tokens("This is a much longer piece of text that should have more tokens.");
        assert!(long > short);
    }

    #[test]
    fn test_estimate_with_pricing() {
        let estimator = Estimator::new();
        let estimate = estimator.estimate("Hello, how are you?", "gpt-4o-mini", 100);
        
        assert!(estimate.input_tokens > 0);
        assert_eq!(estimate.estimated_output_tokens, 100);
        assert!(estimate.min_cost >= 0.0);
        assert!(estimate.max_cost >= estimate.min_cost);
        assert!(estimate.pricing.is_some());
    }

    #[test]
    fn test_estimate_unknown_model() {
        let estimator = Estimator::new();
        // Use a model name that won't match any patterns
        let estimate = estimator.estimate("Test prompt", "totally-fake-nonexistent-model-12345", 50);
        
        assert!(estimate.input_tokens > 0);
        // May or may not have pricing depending on fallback behavior
        // Just check that we get a valid estimate
        assert!(estimate.min_cost >= 0.0);
        assert!(estimate.max_cost >= estimate.min_cost);
    }

    #[test]
    fn test_estimate_batch() {
        let estimator = Estimator::new();
        let prompts = vec![
            "First prompt".to_string(),
            "Second prompt".to_string(),
            "Third prompt".to_string(),
        ];
        
        let batch = estimator.estimate_batch(&prompts, "gpt-4o-mini", 100);
        
        assert_eq!(batch.count, 3);
        assert_eq!(batch.estimates.len(), 3);
        assert!(batch.total_input_tokens > 0);
        assert_eq!(batch.total_estimated_output_tokens, 300); // 100 * 3
    }

    #[test]
    fn test_estimate_batch_empty() {
        let estimator = Estimator::new();
        let batch = estimator.estimate_batch(&[], "gpt-4o-mini", 100);
        
        assert_eq!(batch.count, 0);
        assert_eq!(batch.total_input_tokens, 0);
    }

    #[test]
    fn test_estimator_default() {
        let estimator = Estimator::default();
        let tokens = estimator.count_tokens("test");
        assert!(tokens > 0);
    }
}
