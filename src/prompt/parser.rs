//! Prompt parsing - extract variables from prompt text

use regex::Regex;
use std::collections::HashSet;

/// A parsed prompt with extracted variables
#[derive(Debug, Clone)]
pub struct ParsedPrompt {
    /// Original prompt text
    pub raw: String,
    /// Extracted variable names (deduplicated, in order of first appearance)
    pub variables: Vec<String>,
}

/// Parse a prompt and extract {{variable}} placeholders
pub fn parse(text: &str) -> ParsedPrompt {
    let re = Regex::new(r"\{\{(\w+)\}\}").unwrap();
    let mut seen = HashSet::new();
    let mut variables = Vec::new();

    for cap in re.captures_iter(text) {
        let var_name = cap[1].to_string();
        if seen.insert(var_name.clone()) {
            variables.push(var_name);
        }
    }

    ParsedPrompt {
        raw: text.to_string(),
        variables,
    }
}

/// Check if a prompt has any variables
pub fn has_variables(text: &str) -> bool {
    let re = Regex::new(r"\{\{\w+\}\}").unwrap();
    re.is_match(text)
}

/// Count the number of unique variables in a prompt
pub fn count_variables(text: &str) -> usize {
    parse(text).variables.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_no_variables() {
        let result = parse("Hello world");
        assert!(result.variables.is_empty());
        assert_eq!(result.raw, "Hello world");
    }

    #[test]
    fn test_parse_single_variable() {
        let result = parse("Hello {{name}}");
        assert_eq!(result.variables, vec!["name"]);
    }

    #[test]
    fn test_parse_multiple_variables() {
        let result = parse("Hello {{name}}, your {{item}} is ready");
        assert_eq!(result.variables, vec!["name", "item"]);
    }

    #[test]
    fn test_parse_duplicate_variables() {
        let result = parse("{{x}} and {{x}} and {{y}}");
        assert_eq!(result.variables, vec!["x", "y"]); // Deduped
    }

    #[test]
    fn test_parse_preserves_order() {
        let result = parse("{{c}} {{a}} {{b}} {{a}}");
        assert_eq!(result.variables, vec!["c", "a", "b"]);
    }

    #[test]
    fn test_has_variables_true() {
        assert!(has_variables("Hello {{name}}"));
    }

    #[test]
    fn test_has_variables_false() {
        assert!(!has_variables("Hello world"));
    }

    #[test]
    fn test_count_variables() {
        assert_eq!(count_variables("{{a}} {{b}} {{a}}"), 2);
        assert_eq!(count_variables("no vars"), 0);
    }
}
