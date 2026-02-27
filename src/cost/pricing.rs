//! Model pricing database
//!
//! Embedded pricing data for common models. Prices in USD per million tokens.

/// Pricing information for a model
#[derive(Debug, Clone, Copy)]
pub struct Pricing {
    /// Cost per million input tokens
    pub input_per_million: f64,
    /// Cost per million output tokens
    pub output_per_million: f64,
}

impl Pricing {
    pub const fn new(input: f64, output: f64) -> Self {
        Self {
            input_per_million: input,
            output_per_million: output,
        }
    }

    /// Calculate cost for given token counts
    pub fn calculate(&self, input_tokens: u32, output_tokens: u32) -> f64 {
        let input_cost = (input_tokens as f64 / 1_000_000.0) * self.input_per_million;
        let output_cost = (output_tokens as f64 / 1_000_000.0) * self.output_per_million;
        input_cost + output_cost
    }
}

/// Get pricing for a model by provider and model name
pub fn get_pricing(provider: &str, model: &str) -> Option<Pricing> {
    match provider.to_lowercase().as_str() {
        "openai" => get_openai_pricing(model),
        "anthropic" => get_anthropic_pricing(model),
        "ollama" => Some(Pricing::new(0.0, 0.0)), // Local, free
        "openrouter" => get_openrouter_pricing(model),
        _ => None,
    }
}

fn get_openai_pricing(model: &str) -> Option<Pricing> {
    let model_lower = model.to_lowercase();
    
    // GPT-4o family
    if model_lower.contains("gpt-4o-mini") {
        return Some(Pricing::new(0.15, 0.60));
    }
    if model_lower.contains("gpt-4o") {
        return Some(Pricing::new(2.50, 10.00));
    }
    
    // GPT-4 Turbo
    if model_lower.contains("gpt-4-turbo") || model_lower.contains("gpt-4-1106") {
        return Some(Pricing::new(10.00, 30.00));
    }
    
    // GPT-4 (legacy)
    if model_lower.contains("gpt-4-32k") {
        return Some(Pricing::new(60.00, 120.00));
    }
    if model_lower.contains("gpt-4") {
        return Some(Pricing::new(30.00, 60.00));
    }
    
    // GPT-3.5 Turbo
    if model_lower.contains("gpt-3.5-turbo") {
        return Some(Pricing::new(0.50, 1.50));
    }
    
    // o1 models
    if model_lower.contains("o1-preview") {
        return Some(Pricing::new(15.00, 60.00));
    }
    if model_lower.contains("o1-mini") {
        return Some(Pricing::new(3.00, 12.00));
    }
    
    None
}

fn get_anthropic_pricing(model: &str) -> Option<Pricing> {
    let model_lower = model.to_lowercase();
    
    // Claude 3.5
    if model_lower.contains("claude-3-5-sonnet") || model_lower.contains("claude-sonnet-4") {
        return Some(Pricing::new(3.00, 15.00));
    }
    
    // Claude 3 Opus
    if model_lower.contains("claude-3-opus") || model_lower.contains("claude-opus-4") {
        return Some(Pricing::new(15.00, 75.00));
    }
    
    // Claude 3 Sonnet
    if model_lower.contains("claude-3-sonnet") {
        return Some(Pricing::new(3.00, 15.00));
    }
    
    // Claude 3 Haiku
    if model_lower.contains("claude-3-haiku") {
        return Some(Pricing::new(0.25, 1.25));
    }
    
    // Claude 2
    if model_lower.contains("claude-2") {
        return Some(Pricing::new(8.00, 24.00));
    }
    
    // Claude Instant
    if model_lower.contains("claude-instant") {
        return Some(Pricing::new(0.80, 2.40));
    }
    
    None
}

fn get_openrouter_pricing(model: &str) -> Option<Pricing> {
    // OpenRouter uses the underlying model's pricing
    // Try to infer from model name
    if model.contains("gpt") {
        return get_openai_pricing(model);
    }
    if model.contains("claude") {
        return get_anthropic_pricing(model);
    }
    
    // Fallback for unknown OpenRouter models
    None
}

/// Get pricing for a model, inferring the provider
pub fn get_pricing_for_model(model: &str) -> Option<Pricing> {
    // Try to infer provider from model name
    let model_lower = model.to_lowercase();
    
    if model_lower.starts_with("gpt-") || model_lower.starts_with("o1-") {
        return get_pricing("openai", model);
    }
    if model_lower.starts_with("claude") {
        return get_pricing("anthropic", model);
    }
    
    // Try all providers
    for provider in ["openai", "anthropic", "ollama"] {
        if let Some(p) = get_pricing(provider, model) {
            return Some(p);
        }
    }
    
    None
}

/// List all known models with their providers
pub fn list_models() -> Vec<(&'static str, &'static str, Pricing)> {
    vec![
        // OpenAI
        ("openai", "gpt-4o", Pricing::new(2.50, 10.00)),
        ("openai", "gpt-4o-mini", Pricing::new(0.15, 0.60)),
        ("openai", "gpt-4-turbo", Pricing::new(10.00, 30.00)),
        ("openai", "gpt-4", Pricing::new(30.00, 60.00)),
        ("openai", "gpt-3.5-turbo", Pricing::new(0.50, 1.50)),
        ("openai", "o1-preview", Pricing::new(15.00, 60.00)),
        ("openai", "o1-mini", Pricing::new(3.00, 12.00)),
        // Anthropic
        ("anthropic", "claude-3-5-sonnet", Pricing::new(3.00, 15.00)),
        ("anthropic", "claude-3-opus", Pricing::new(15.00, 75.00)),
        ("anthropic", "claude-3-sonnet", Pricing::new(3.00, 15.00)),
        ("anthropic", "claude-3-haiku", Pricing::new(0.25, 1.25)),
        // Ollama (local)
        ("ollama", "*", Pricing::new(0.0, 0.0)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_openai_pricing() {
        let p = get_pricing("openai", "gpt-4o-mini").unwrap();
        assert_eq!(p.input_per_million, 0.15);
        assert_eq!(p.output_per_million, 0.60);
    }

    #[test]
    fn test_get_openai_gpt4o() {
        let p = get_pricing("openai", "gpt-4o").unwrap();
        assert_eq!(p.input_per_million, 2.50);
    }

    #[test]
    fn test_get_anthropic_pricing() {
        let p = get_pricing("anthropic", "claude-3-haiku").unwrap();
        assert!(p.input_per_million > 0.0);
        assert_eq!(p.input_per_million, 0.25);
    }

    #[test]
    fn test_get_anthropic_opus() {
        let p = get_pricing("anthropic", "claude-3-opus").unwrap();
        assert_eq!(p.input_per_million, 15.00);
    }

    #[test]
    fn test_unknown_model() {
        assert!(get_pricing("openai", "gpt-99").is_none());
    }

    #[test]
    fn test_ollama_free() {
        let p = get_pricing("ollama", "llama3").unwrap();
        assert_eq!(p.input_per_million, 0.0);
        assert_eq!(p.output_per_million, 0.0);
    }

    #[test]
    fn test_case_insensitive_provider() {
        assert!(get_pricing("OpenAI", "gpt-4o-mini").is_some());
        assert!(get_pricing("ANTHROPIC", "claude-3-haiku").is_some());
    }

    #[test]
    fn test_calculate_cost() {
        let pricing = Pricing::new(1.0, 2.0); // $1/M input, $2/M output
        // 1000 input + 500 output = $0.001 + $0.001 = $0.002
        let cost = pricing.calculate(1000, 500);
        assert!((cost - 0.002).abs() < 0.0001);
    }

    #[test]
    fn test_calculate_cost_gpt4o_mini() {
        let pricing = get_pricing("openai", "gpt-4o-mini").unwrap();
        // 1M input + 1M output = $0.15 + $0.60 = $0.75
        let cost = pricing.calculate(1_000_000, 1_000_000);
        assert!((cost - 0.75).abs() < 0.001);
    }

    #[test]
    fn test_list_models() {
        let models = list_models();
        assert!(models.len() >= 10);
        assert!(models.iter().any(|(p, m, _)| *p == "openai" && *m == "gpt-4o"));
    }
}
