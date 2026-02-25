//! Prompt loading - read prompts from files or stdin

use std::io::{self, BufRead, Read};
use std::path::Path;

use crate::error::{Error, Result};
use super::parser::{parse, ParsedPrompt};

/// Load a prompt from a file path
pub fn load_file<P: AsRef<Path>>(path: P) -> Result<ParsedPrompt> {
    let path = path.as_ref();
    let content = std::fs::read_to_string(path)
        .map_err(|e| Error::Input {
            message: format!("Failed to read prompt file: {}", e),
            path: Some(path.to_path_buf()),
            line: None,
        })?;
    
    Ok(parse(&content))
}

/// Load a prompt from stdin
pub fn load_stdin() -> Result<ParsedPrompt> {
    let mut content = String::new();
    io::stdin().read_to_string(&mut content)
        .map_err(|e| Error::Input {
            message: format!("Failed to read from stdin: {}", e),
            path: None,
            line: None,
        })?;
    
    Ok(parse(&content))
}

/// Load a prompt from a string (convenience for testing)
pub fn load_string(content: &str) -> ParsedPrompt {
    parse(content)
}

/// Check if a path refers to stdin ("-")
pub fn is_stdin(path: &Path) -> bool {
    path.to_str() == Some("-")
}

/// Load a prompt from either a file or stdin
pub fn load<P: AsRef<Path>>(path: P) -> Result<ParsedPrompt> {
    let path = path.as_ref();
    if is_stdin(path) {
        load_stdin()
    } else {
        load_file(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_load_file() {
        let mut file = NamedTempFile::new().unwrap();
        // Double braces to escape in format string: {{{{ becomes {{
        file.write_all(b"Hello {{name}}!").unwrap();
        file.flush().unwrap();
        
        let prompt = load_file(file.path()).unwrap();
        assert!(prompt.raw.contains("Hello"));
        assert_eq!(prompt.variables, vec!["name"]);
    }

    #[test]
    fn test_load_file_not_found() {
        let result = load_file("/nonexistent/path/prompt.txt");
        assert!(result.is_err());
    }

    #[test]
    fn test_load_string() {
        let prompt = load_string("Test {{var}}");
        assert_eq!(prompt.raw, "Test {{var}}");
        assert_eq!(prompt.variables, vec!["var"]);
    }

    #[test]
    fn test_is_stdin() {
        assert!(is_stdin(Path::new("-")));
        assert!(!is_stdin(Path::new("file.txt")));
        assert!(!is_stdin(Path::new("-file.txt")));
    }

    #[test]
    fn test_load_from_file() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "Prompt content").unwrap();
        
        let prompt = load(file.path()).unwrap();
        assert!(prompt.raw.contains("Prompt content"));
    }
}
