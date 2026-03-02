//! Error types for the application

use std::path::PathBuf;
use thiserror::Error;

/// Main error type for promptfoo-lite
#[derive(Error, Debug)]
pub enum Error {
    #[error("API error from {provider}: {message}")]
    Api {
        provider: String,
        message: String,
        retryable: bool,
    },

    #[error("Input error: {message}")]
    Input {
        message: String,
        path: Option<PathBuf>,
        line: Option<usize>,
    },

    #[error("Missing API key: set {env_var} environment variable for {provider}")]
    Auth { provider: String, env_var: String },

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("Not implemented: {0}")]
    NotImplemented(String),
}

impl Error {
    /// Get the exit code for this error
    pub fn exit_code(&self) -> i32 {
        match self {
            Error::Api { .. } => 1,
            Error::Input { .. } => 2,
            Error::Auth { .. } => 3,
            Error::NotImplemented(_) => 4,
            _ => 1,
        }
    }

    /// Check if this error is retryable
    pub fn is_retryable(&self) -> bool {
        match self {
            Error::Api { retryable, .. } => *retryable,
            Error::Http(e) => e.is_timeout() || e.is_connect(),
            _ => false,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exit_codes() {
        assert_eq!(
            Error::Api {
                provider: "test".into(),
                message: "fail".into(),
                retryable: false
            }
            .exit_code(),
            1
        );
        assert_eq!(
            Error::Input {
                message: "bad".into(),
                path: None,
                line: None
            }
            .exit_code(),
            2
        );
        assert_eq!(
            Error::Auth {
                provider: "openai".into(),
                env_var: "OPENAI_API_KEY".into()
            }
            .exit_code(),
            3
        );
    }

    #[test]
    fn test_retryable() {
        assert!(Error::Api {
            provider: "test".into(),
            message: "rate limit".into(),
            retryable: true
        }
        .is_retryable());
        assert!(!Error::Api {
            provider: "test".into(),
            message: "bad request".into(),
            retryable: false
        }
        .is_retryable());
    }

    #[test]
    fn test_error_display() {
        let err = Error::Auth {
            provider: "openai".into(),
            env_var: "OPENAI_API_KEY".into(),
        };
        assert!(err.to_string().contains("OPENAI_API_KEY"));
    }
}
