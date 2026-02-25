//! Test case types

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A single test case for prompt evaluation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCase {
    /// Variables to substitute into the prompt
    #[serde(default)]
    pub vars: HashMap<String, String>,
    
    /// Optional expected output (for evaluation)
    #[serde(default)]
    pub expected: Option<String>,
    
    /// Optional description/name for this case
    #[serde(default)]
    pub description: Option<String>,
    
    /// Optional metadata
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
}

impl TestCase {
    /// Create a new test case with just variables
    pub fn new(vars: HashMap<String, String>) -> Self {
        Self {
            vars,
            expected: None,
            description: None,
            metadata: HashMap::new(),
        }
    }

    /// Create a test case with expected output
    pub fn with_expected(vars: HashMap<String, String>, expected: String) -> Self {
        Self {
            vars,
            expected: Some(expected),
            description: None,
            metadata: HashMap::new(),
        }
    }
}

impl Default for TestCase {
    fn default() -> Self {
        Self {
            vars: HashMap::new(),
            expected: None,
            description: None,
            metadata: HashMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_test_case() {
        let vars = HashMap::from([("name".into(), "Katie".into())]);
        let tc = TestCase::new(vars.clone());
        assert_eq!(tc.vars, vars);
        assert!(tc.expected.is_none());
    }

    #[test]
    fn test_with_expected() {
        let vars = HashMap::from([("x".into(), "1".into())]);
        let tc = TestCase::with_expected(vars, "expected output".into());
        assert_eq!(tc.expected, Some("expected output".into()));
    }

    #[test]
    fn test_deserialize_minimal() {
        let json = r#"{"vars": {"a": "1"}}"#;
        let tc: TestCase = serde_json::from_str(json).unwrap();
        assert_eq!(tc.vars.get("a"), Some(&"1".to_string()));
    }

    #[test]
    fn test_deserialize_full() {
        let json = r#"{
            "vars": {"name": "test"},
            "expected": "hello test",
            "description": "basic test"
        }"#;
        let tc: TestCase = serde_json::from_str(json).unwrap();
        assert_eq!(tc.description, Some("basic test".into()));
    }

    #[test]
    fn test_deserialize_empty() {
        let json = r#"{}"#;
        let tc: TestCase = serde_json::from_str(json).unwrap();
        assert!(tc.vars.is_empty());
    }
}
