//! Test case types

use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;

/// A single test case for prompt evaluation
#[derive(Debug, Clone, Default, Serialize)]
pub struct TestCase {
    /// Variables to substitute into the prompt
    pub vars: HashMap<String, String>,

    /// Optional expected output (for evaluation)
    pub expected: Option<String>,

    /// Optional description/name for this case
    pub description: Option<String>,

    /// Optional metadata
    pub metadata: HashMap<String, serde_json::Value>,
}

// Custom deserializer to support both nested {"vars": {...}} and flat {"key": "value"} formats
impl<'de> Deserialize<'de> for TestCase {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value: serde_json::Value = serde_json::Value::deserialize(deserializer)?;

        if let serde_json::Value::Object(map) = value {
            // Check if this is nested format (has "vars" key with object value)
            if let Some(serde_json::Value::Object(vars_obj)) = map.get("vars") {
                // Nested format: {"vars": {...}, "expected": ..., "description": ...}
                let vars: HashMap<String, String> = vars_obj
                    .iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                    .collect();

                let expected = map
                    .get("expected")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let description = map
                    .get("description")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let metadata = map
                    .get("metadata")
                    .and_then(|v| v.as_object())
                    .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();

                Ok(TestCase {
                    vars,
                    expected,
                    description,
                    metadata,
                })
            } else {
                // Flat format: {"input": "text", "style": "formal"}
                // All string values become vars, reserved keys handled specially
                let mut vars = HashMap::new();
                let mut expected = None;
                let mut description = None;
                let mut metadata = HashMap::new();

                for (k, v) in map {
                    match k.as_str() {
                        "expected" => expected = v.as_str().map(|s| s.to_string()),
                        "description" => description = v.as_str().map(|s| s.to_string()),
                        "metadata" => {
                            if let serde_json::Value::Object(m) = v {
                                metadata = m.into_iter().collect();
                            }
                        }
                        _ => {
                            // Treat as variable - convert to string
                            let str_val = match v {
                                serde_json::Value::String(s) => s,
                                serde_json::Value::Number(n) => n.to_string(),
                                serde_json::Value::Bool(b) => b.to_string(),
                                _ => v.to_string(),
                            };
                            vars.insert(k, str_val);
                        }
                    }
                }

                Ok(TestCase {
                    vars,
                    expected,
                    description,
                    metadata,
                })
            }
        } else {
            Err(serde::de::Error::custom("expected JSON object"))
        }
    }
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

    #[test]
    fn test_deserialize_flat_format() {
        // Flat format per spec Section 5.2
        let json = r#"{"input": "Hello world", "style": "formal"}"#;
        let tc: TestCase = serde_json::from_str(json).unwrap();
        assert_eq!(tc.vars.get("input"), Some(&"Hello world".to_string()));
        assert_eq!(tc.vars.get("style"), Some(&"formal".to_string()));
    }

    #[test]
    fn test_deserialize_flat_with_expected() {
        let json = r#"{"input": "test", "expected": "output"}"#;
        let tc: TestCase = serde_json::from_str(json).unwrap();
        assert_eq!(tc.vars.get("input"), Some(&"test".to_string()));
        assert_eq!(tc.expected, Some("output".to_string()));
        // "expected" should not be in vars
        assert!(tc.vars.get("expected").is_none());
    }

    #[test]
    fn test_deserialize_flat_with_numbers() {
        let json = r#"{"count": 42, "enabled": true}"#;
        let tc: TestCase = serde_json::from_str(json).unwrap();
        assert_eq!(tc.vars.get("count"), Some(&"42".to_string()));
        assert_eq!(tc.vars.get("enabled"), Some(&"true".to_string()));
    }
}
