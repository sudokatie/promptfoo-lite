//! Template rendering - substitute variables in prompts

use regex::Regex;
use std::collections::HashMap;

use super::parser::ParsedPrompt;

/// Result of rendering a prompt template
#[derive(Debug, Clone)]
pub struct RenderResult {
    /// The rendered text with variables substituted
    pub text: String,
    /// Variables that were referenced but not provided
    pub missing: Vec<String>,
}

/// Render a parsed prompt with the given variables
///
/// Variable resolution order (highest to lowest priority):
/// 1. Explicit vars passed in
/// 2. Environment variables with PROMPTFOO_VAR_ prefix
pub fn render(prompt: &ParsedPrompt, vars: &HashMap<String, String>) -> RenderResult {
    let re = Regex::new(r"\{\{(\w+)\}\}").unwrap();
    let mut missing = Vec::new();

    let text = re
        .replace_all(&prompt.raw, |caps: &regex::Captures| {
            let var_name = &caps[1];
            // Check explicit vars first
            if let Some(value) = vars.get(var_name) {
                return value.clone();
            }
            // Check environment variables with PROMPTFOO_VAR_ prefix
            let env_key = format!("PROMPTFOO_VAR_{}", var_name.to_uppercase());
            if let Ok(value) = std::env::var(&env_key) {
                return value;
            }
            // Not found - add to missing and return empty string
            if !missing.contains(&var_name.to_string()) {
                missing.push(var_name.to_string());
            }
            String::new()
        })
        .to_string();

    RenderResult { text, missing }
}

/// Render a prompt string directly (convenience function)
pub fn render_string(text: &str, vars: &HashMap<String, String>) -> RenderResult {
    let prompt = super::parser::parse(text);
    render(&prompt, vars)
}

/// Check if all required variables are provided
pub fn validate_vars(prompt: &ParsedPrompt, vars: &HashMap<String, String>) -> Vec<String> {
    prompt
        .variables
        .iter()
        .filter(|v| !vars.contains_key(*v))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prompt::parser::parse;

    #[test]
    fn test_render_no_vars() {
        let prompt = parse("Hello world");
        let vars = HashMap::new();
        let result = render(&prompt, &vars);
        assert_eq!(result.text, "Hello world");
        assert!(result.missing.is_empty());
    }

    #[test]
    fn test_render_all_vars() {
        let prompt = parse("Hello {{name}}, your code is {{status}}");
        let vars = HashMap::from([
            ("name".into(), "Katie".into()),
            ("status".into(), "great".into()),
        ]);
        let result = render(&prompt, &vars);
        assert_eq!(result.text, "Hello Katie, your code is great");
        assert!(result.missing.is_empty());
    }

    #[test]
    fn test_render_missing_var() {
        let prompt = parse("Hello {{name}}");
        let vars = HashMap::new();
        let result = render(&prompt, &vars);
        assert_eq!(result.text, "Hello ");
        assert_eq!(result.missing, vec!["name"]);
    }

    #[test]
    fn test_render_partial_vars() {
        let prompt = parse("{{greeting}} {{name}}!");
        let vars = HashMap::from([("greeting".into(), "Hi".into())]);
        let result = render(&prompt, &vars);
        assert_eq!(result.text, "Hi !");
        assert_eq!(result.missing, vec!["name"]);
    }

    #[test]
    fn test_render_duplicate_var() {
        let prompt = parse("{{x}} and {{x}}");
        let vars = HashMap::from([("x".into(), "val".into())]);
        let result = render(&prompt, &vars);
        assert_eq!(result.text, "val and val");
    }

    #[test]
    fn test_render_string_convenience() {
        let vars = HashMap::from([("name".into(), "World".into())]);
        let result = render_string("Hello {{name}}", &vars);
        assert_eq!(result.text, "Hello World");
    }

    #[test]
    fn test_validate_vars_all_present() {
        let prompt = parse("{{a}} {{b}}");
        let vars = HashMap::from([("a".into(), "1".into()), ("b".into(), "2".into())]);
        let missing = validate_vars(&prompt, &vars);
        assert!(missing.is_empty());
    }

    #[test]
    fn test_validate_vars_some_missing() {
        let prompt = parse("{{a}} {{b}} {{c}}");
        let vars = HashMap::from([("a".into(), "1".into())]);
        let missing = validate_vars(&prompt, &vars);
        assert_eq!(missing.len(), 2);
        assert!(missing.contains(&"b".to_string()));
        assert!(missing.contains(&"c".to_string()));
    }
}
