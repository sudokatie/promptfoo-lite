//! promptfoo-lite - Minimal prompt A/B testing CLI
//!
//! Compare prompts side-by-side without config files or bloat.

pub mod cli;
pub mod prompt;
pub mod provider;
pub mod runner;
pub mod cost;
pub mod output;
pub mod cases;
pub mod error;
pub mod types;

pub use error::{Error, Result};
pub use types::{Cost, Response, RequestConfig};
