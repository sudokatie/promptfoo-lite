//! promptfoo-lite - Minimal prompt A/B testing CLI
//!
//! Compare prompts side-by-side without config files or bloat.

pub mod cases;
pub mod cli;
pub mod cost;
pub mod error;
pub mod output;
pub mod prompt;
pub mod provider;
pub mod runner;
pub mod types;

pub use error::{Error, Result};
pub use types::{Cost, RequestConfig, Response};
