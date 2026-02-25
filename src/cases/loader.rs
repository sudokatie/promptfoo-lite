//! Test case loading - parse JSON and JSONL files

use std::path::Path;

use crate::error::{Error, Result};
use super::types::TestCase;

/// Detected format of test case input
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    /// JSON array of test cases
    Json,
    /// JSON Lines (one object per line)
    Jsonl,
}

/// Detect the format of test case content
pub fn detect_format(content: &str) -> Format {
    let trimmed = content.trim_start();
    if trimmed.starts_with('[') {
        Format::Json
    } else {
        Format::Jsonl
    }
}

/// Load test cases from JSON array format
pub fn load_json(content: &str) -> Result<Vec<TestCase>> {
    serde_json::from_str(content)
        .map_err(|e| Error::Input {
            message: format!("Failed to parse JSON: {}", e),
            path: None,
            line: None,
        })
}

/// Load test cases from JSONL format (one JSON object per line)
pub fn load_jsonl(content: &str) -> Result<Vec<TestCase>> {
    let mut cases = Vec::new();
    
    for (line_num, line) in content.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        
        let case: TestCase = serde_json::from_str(line)
            .map_err(|e| Error::Input {
                message: format!("Failed to parse JSONL: {}", e),
                path: None,
                line: Some(line_num + 1),
            })?;
        cases.push(case);
    }
    
    Ok(cases)
}

/// Load test cases from content, auto-detecting format
pub fn load_content(content: &str) -> Result<Vec<TestCase>> {
    match detect_format(content) {
        Format::Json => load_json(content),
        Format::Jsonl => load_jsonl(content),
    }
}

/// Load test cases from a file
pub fn load_file<P: AsRef<Path>>(path: P) -> Result<Vec<TestCase>> {
    let path = path.as_ref();
    let content = std::fs::read_to_string(path)
        .map_err(|e| Error::Input {
            message: format!("Failed to read test cases file: {}", e),
            path: Some(path.to_path_buf()),
            line: None,
        })?;
    
    load_content(&content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_json_format() {
        assert_eq!(detect_format("[{\"vars\": {}}]"), Format::Json);
        assert_eq!(detect_format("  [{\"vars\": {}}]"), Format::Json);
    }

    #[test]
    fn test_detect_jsonl_format() {
        assert_eq!(detect_format("{\"vars\": {}}"), Format::Jsonl);
        assert_eq!(detect_format("{\"a\": 1}\n{\"b\": 2}"), Format::Jsonl);
    }

    #[test]
    fn test_load_json_array() {
        let content = r#"[{"vars": {"a": "1"}}, {"vars": {"b": "2"}}]"#;
        let cases = load_json(content).unwrap();
        assert_eq!(cases.len(), 2);
        assert_eq!(cases[0].vars.get("a"), Some(&"1".to_string()));
    }

    #[test]
    fn test_load_jsonl() {
        let content = "{\"vars\": {\"a\": \"1\"}}\n{\"vars\": {\"b\": \"2\"}}";
        let cases = load_jsonl(content).unwrap();
        assert_eq!(cases.len(), 2);
    }

    #[test]
    fn test_load_jsonl_skips_empty_lines() {
        let content = "{\"vars\": {}}\n\n{\"vars\": {}}\n";
        let cases = load_jsonl(content).unwrap();
        assert_eq!(cases.len(), 2);
    }

    #[test]
    fn test_load_content_auto_json() {
        let content = r#"[{"vars": {"x": "1"}}]"#;
        let cases = load_content(content).unwrap();
        assert_eq!(cases.len(), 1);
    }

    #[test]
    fn test_load_content_auto_jsonl() {
        let content = "{\"vars\": {}}";
        let cases = load_content(content).unwrap();
        assert_eq!(cases.len(), 1);
    }

    #[test]
    fn test_invalid_json_error() {
        let result = load_json("not json");
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_jsonl_error_includes_line() {
        let content = "{\"vars\": {}}\ninvalid";
        let result = load_jsonl(content);
        assert!(result.is_err());
        if let Err(Error::Input { line, .. }) = result {
            assert_eq!(line, Some(2));
        }
    }
}
