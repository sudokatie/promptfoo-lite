//! Test case loading - parse JSON, JSONL, and CSV files

use std::collections::HashMap;
use std::path::Path;

use super::types::TestCase;
use crate::error::{Error, Result};

/// Detected format of test case input
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    /// JSON array of test cases
    Json,
    /// JSON Lines (one object per line)
    Jsonl,
    /// Comma-separated values
    Csv,
}

/// Detect the format of test case content
pub fn detect_format(content: &str) -> Format {
    let trimmed = content.trim_start();
    if trimmed.starts_with('[') {
        Format::Json
    } else if looks_like_csv(trimmed) {
        Format::Csv
    } else {
        Format::Jsonl
    }
}

/// Heuristic check for CSV format
fn looks_like_csv(content: &str) -> bool {
    let first_line = content.lines().next().unwrap_or("");

    // CSV header line contains commas and no JSON markers
    if !first_line.contains(',') {
        return false;
    }

    // Reject if it looks like JSON (starts with { or [)
    let trimmed = first_line.trim();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return false;
    }

    // Check if header contains valid column names (alphanumeric with underscores)
    let columns: Vec<&str> = first_line.split(',').collect();
    if columns.len() < 2 {
        return false;
    }

    // All columns should be valid identifiers
    columns.iter().all(|col| {
        let trimmed = col.trim();
        !trimmed.is_empty()
            && trimmed
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    })
}

/// Load test cases from JSON array format
pub fn load_json(content: &str) -> Result<Vec<TestCase>> {
    serde_json::from_str(content).map_err(|e| Error::Input {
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

        let case: TestCase = serde_json::from_str(line).map_err(|e| Error::Input {
            message: format!("Failed to parse JSONL: {}", e),
            path: None,
            line: Some(line_num + 1),
        })?;
        cases.push(case);
    }

    Ok(cases)
}

/// Load test cases from CSV format
///
/// First row is header (column names become variable names).
/// Special columns: "expected", "description" are handled as TestCase fields.
pub fn load_csv(content: &str) -> Result<Vec<TestCase>> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .trim(csv::Trim::All)
        .from_reader(content.as_bytes());

    let headers: Vec<String> = reader
        .headers()
        .map_err(|e| Error::Input {
            message: format!("Failed to parse CSV headers: {}", e),
            path: None,
            line: Some(1),
        })?
        .iter()
        .map(|s| s.to_string())
        .collect();

    let mut cases = Vec::new();

    for (row_num, result) in reader.records().enumerate() {
        let record = result.map_err(|e| Error::Input {
            message: format!("Failed to parse CSV row: {}", e),
            path: None,
            line: Some(row_num + 2), // +2 for header and 0-indexing
        })?;

        let mut vars = HashMap::new();
        let mut expected = None;
        let mut description = None;

        for (i, value) in record.iter().enumerate() {
            if i >= headers.len() {
                continue;
            }

            let key = &headers[i];
            let value = value.to_string();

            match key.as_str() {
                "expected" => expected = Some(value),
                "description" => description = Some(value),
                _ => {
                    vars.insert(key.clone(), value);
                }
            }
        }

        cases.push(TestCase {
            vars,
            expected,
            description,
            metadata: HashMap::new(),
        });
    }

    Ok(cases)
}

/// Load test cases from content, auto-detecting format
pub fn load_content(content: &str) -> Result<Vec<TestCase>> {
    match detect_format(content) {
        Format::Json => load_json(content),
        Format::Jsonl => load_jsonl(content),
        Format::Csv => load_csv(content),
    }
}

/// Load test cases from a file
pub fn load_file<P: AsRef<Path>>(path: P) -> Result<Vec<TestCase>> {
    let path = path.as_ref();
    let content = std::fs::read_to_string(path).map_err(|e| Error::Input {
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

    #[test]
    fn test_detect_csv_format() {
        assert_eq!(detect_format("name,input\nalice,hello"), Format::Csv);
        assert_eq!(detect_format("a,b,c\n1,2,3"), Format::Csv);
    }

    #[test]
    fn test_detect_csv_vs_json() {
        // JSON objects should not be detected as CSV
        assert_eq!(detect_format("{\"a\": 1, \"b\": 2}"), Format::Jsonl);
    }

    #[test]
    fn test_load_csv_basic() {
        let content = "name,input\nalice,hello\nbob,world";
        let cases = load_csv(content).unwrap();
        assert_eq!(cases.len(), 2);
        assert_eq!(cases[0].vars.get("name"), Some(&"alice".to_string()));
        assert_eq!(cases[0].vars.get("input"), Some(&"hello".to_string()));
        assert_eq!(cases[1].vars.get("name"), Some(&"bob".to_string()));
    }

    #[test]
    fn test_load_csv_with_expected() {
        let content = "input,expected\nhello,greeting\nbye,farewell";
        let cases = load_csv(content).unwrap();
        assert_eq!(cases.len(), 2);
        assert_eq!(cases[0].vars.get("input"), Some(&"hello".to_string()));
        assert_eq!(cases[0].expected, Some("greeting".to_string()));
        // expected should not be in vars
        assert!(cases[0].vars.get("expected").is_none());
    }

    #[test]
    fn test_load_csv_with_description() {
        let content = "input,description\ntest,basic test case";
        let cases = load_csv(content).unwrap();
        assert_eq!(cases[0].description, Some("basic test case".to_string()));
    }

    #[test]
    fn test_load_csv_trims_whitespace() {
        let content = "name , input\n alice , hello ";
        let cases = load_csv(content).unwrap();
        assert_eq!(cases[0].vars.get("name"), Some(&"alice".to_string()));
        assert_eq!(cases[0].vars.get("input"), Some(&"hello".to_string()));
    }

    #[test]
    fn test_load_content_auto_csv() {
        let content = "a,b,c\n1,2,3";
        let cases = load_content(content).unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].vars.get("a"), Some(&"1".to_string()));
    }
}
