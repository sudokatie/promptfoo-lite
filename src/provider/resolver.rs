//! Model resolution - parse model strings and infer providers

use crate::error::{Error, Result};

/// Parse a model string into provider and model name
///
/// Accepts formats:
/// - "gpt-4o" -> (None, "gpt-4o")
/// - "openai/gpt-4o" -> (Some("openai"), "gpt-4o")
pub fn parse_model_string(model: &str) -> (Option<&str>, &str) {
    if let Some(idx) = model.find('/') {
        let (provider, model_name) = model.split_at(idx);
        (Some(provider), &model_name[1..])
    } else {
        (None, model)
    }
}

/// Infer the provider from a model name
pub fn infer_provider(model: &str) -> &'static str {
    let model_lower = model.to_lowercase();

    // OpenAI models
    if model_lower.starts_with("gpt-")
        || model_lower.starts_with("o1-")
        || model_lower.starts_with("o3-")
        || model_lower.contains("davinci")
        || model_lower.contains("curie")
        || model_lower.contains("babbage")
        || model_lower.contains("ada")
    {
        return "openai";
    }

    // Anthropic models
    if model_lower.starts_with("claude") {
        return "anthropic";
    }

    // Google models
    if model_lower.starts_with("gemini") || model_lower.starts_with("palm") {
        return "google";
    }

    // Mistral models
    if model_lower.starts_with("mistral") || model_lower.starts_with("mixtral") {
        return "mistral";
    }

    // Default to ollama for unknown models (assume local)
    "ollama"
}

/// Resolve provider and model from a model string
pub fn resolve(model: &str) -> (&'static str, &str) {
    let (explicit_provider, model_name) = parse_model_string(model);

    let provider = match explicit_provider {
        Some(p) => match p.to_lowercase().as_str() {
            "openai" => "openai",
            "anthropic" => "anthropic",
            "ollama" => "ollama",
            "openrouter" => "openrouter",
            "google" => "google",
            "mistral" => "mistral",
            _ => "ollama", // Unknown provider, try ollama
        },
        None => infer_provider(model_name),
    };

    (provider, model_name)
}

/// Get the API key environment variable for a provider
pub fn api_key_env_var(provider: &str) -> Option<&'static str> {
    match provider {
        "openai" => Some("OPENAI_API_KEY"),
        "anthropic" => Some("ANTHROPIC_API_KEY"),
        "openrouter" => Some("OPENROUTER_API_KEY"),
        "google" => Some("GOOGLE_API_KEY"),
        "mistral" => Some("MISTRAL_API_KEY"),
        "ollama" => None, // No API key needed
        _ => None,
    }
}

/// Check if API key is available for a provider
pub fn check_api_key(provider: &str) -> Result<String> {
    if let Some(env_var) = api_key_env_var(provider) {
        std::env::var(env_var).map_err(|_| Error::Auth {
            provider: provider.to_string(),
            env_var: env_var.to_string(),
        })
    } else {
        // No API key needed (e.g., ollama)
        Ok(String::new())
    }
}

/// Create a provider instance from a model string
pub fn create_provider(model: &str) -> Result<Box<dyn super::Provider + Send + Sync>> {
    let (provider_name, model_name) = resolve(model);

    match provider_name {
        "openai" => {
            let api_key = check_api_key("openai")?;
            Ok(Box::new(super::openai::OpenAiProvider::new(
                api_key,
                model_name.to_string(),
            )))
        }
        "anthropic" => {
            let api_key = check_api_key("anthropic")?;
            Ok(Box::new(super::anthropic::AnthropicProvider::new(
                api_key,
                model_name.to_string(),
            )))
        }
        "openrouter" => {
            let api_key = check_api_key("openrouter")?;
            Ok(Box::new(super::openrouter::OpenRouterProvider::new(
                api_key,
                model_name.to_string(),
            )))
        }
        "ollama" => Ok(Box::new(super::ollama::OllamaProvider::new(
            model_name.to_string(),
        ))),
        _ => {
            // Default to ollama for unknown providers
            Ok(Box::new(super::ollama::OllamaProvider::new(
                model_name.to_string(),
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_model() {
        let (provider, model) = parse_model_string("gpt-4o");
        assert!(provider.is_none());
        assert_eq!(model, "gpt-4o");
    }

    #[test]
    fn test_parse_explicit_provider() {
        let (provider, model) = parse_model_string("openai/gpt-4o");
        assert_eq!(provider, Some("openai"));
        assert_eq!(model, "gpt-4o");
    }

    #[test]
    fn test_parse_with_nested_slash() {
        let (provider, model) = parse_model_string("openrouter/anthropic/claude-3");
        assert_eq!(provider, Some("openrouter"));
        assert_eq!(model, "anthropic/claude-3");
    }

    #[test]
    fn test_infer_openai() {
        assert_eq!(infer_provider("gpt-4o"), "openai");
        assert_eq!(infer_provider("gpt-3.5-turbo"), "openai");
        assert_eq!(infer_provider("o1-preview"), "openai");
    }

    #[test]
    fn test_infer_anthropic() {
        assert_eq!(infer_provider("claude-3-haiku"), "anthropic");
        assert_eq!(infer_provider("claude-sonnet-4"), "anthropic");
    }

    #[test]
    fn test_infer_google() {
        assert_eq!(infer_provider("gemini-pro"), "google");
    }

    #[test]
    fn test_infer_mistral() {
        assert_eq!(infer_provider("mistral-large"), "mistral");
        assert_eq!(infer_provider("mixtral-8x7b"), "mistral");
    }

    #[test]
    fn test_infer_ollama_default() {
        assert_eq!(infer_provider("llama3"), "ollama");
        assert_eq!(infer_provider("qwen2"), "ollama");
    }

    #[test]
    fn test_resolve_with_explicit() {
        let (provider, model) = resolve("anthropic/claude-3-haiku");
        assert_eq!(provider, "anthropic");
        assert_eq!(model, "claude-3-haiku");
    }

    #[test]
    fn test_resolve_with_inference() {
        let (provider, model) = resolve("gpt-4o");
        assert_eq!(provider, "openai");
        assert_eq!(model, "gpt-4o");
    }

    #[test]
    fn test_api_key_env_var() {
        assert_eq!(api_key_env_var("openai"), Some("OPENAI_API_KEY"));
        assert_eq!(api_key_env_var("anthropic"), Some("ANTHROPIC_API_KEY"));
        assert_eq!(api_key_env_var("ollama"), None);
    }
}
