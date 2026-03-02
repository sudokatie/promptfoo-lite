//! CLI argument definitions

use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

/// Minimal prompt A/B testing CLI
#[derive(Parser, Debug)]
#[command(name = "pf")]
#[command(about = "Minimal prompt A/B testing CLI")]
#[command(version)]
pub struct Args {
    #[command(subcommand)]
    pub command: Command,

    /// Verbosity level
    #[arg(long, action = clap::ArgAction::Count, global = true)]
    pub verbose: u8,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Compare two prompts side by side
    Compare(CompareArgs),
    /// Run a single prompt
    Run(RunArgs),
    /// List available models
    Models(ModelsArgs),
    /// Estimate cost without running
    Cost(CostArgs),
}

#[derive(Parser, Debug)]
pub struct CompareArgs {
    /// First prompt file
    pub prompt_a: PathBuf,

    /// Second prompt file
    pub prompt_b: PathBuf,

    /// Model to use (provider/model or just model name)
    #[arg(short, long, default_value_t = default_model())]
    pub model: String,

    /// Variable in key=value format
    #[arg(short = 'v', long = "var", value_parser = parse_var)]
    pub vars: Vec<(String, String)>,

    /// Test cases file (JSON or JSONL), or "-" for stdin
    #[arg(short, long)]
    pub cases: Option<String>,

    /// Runs per test case
    #[arg(short = 'n', long, default_value = "1")]
    pub runs: usize,

    /// Output format
    #[arg(short, long, default_value = "text")]
    pub output: OutputFormat,

    /// Write output to file
    #[arg(short = 'f', long)]
    pub file: Option<PathBuf>,

    /// Use LLM as judge to score outputs (specify model)
    #[arg(short = 'j', long)]
    pub judge: Option<String>,

    /// Custom rubric file for judging
    #[arg(long)]
    pub judge_rubric: Option<PathBuf>,

    /// Temperature for model
    #[arg(long, default_value = "0.7")]
    pub temperature: f32,

    /// Maximum output tokens
    #[arg(long, default_value = "1024")]
    pub max_tokens: u32,

    /// Number of parallel requests
    #[arg(short = 'p', long, default_value_t = default_parallel())]
    pub parallel: usize,

    /// Request timeout in seconds
    #[arg(short = 't', long, default_value_t = default_timeout())]
    pub timeout: u64,

    /// Disable streaming
    #[arg(long)]
    pub no_stream: bool,

    /// Disable color output
    #[arg(long)]
    pub no_color: bool,

    /// Suppress progress output
    #[arg(short = 'q', long)]
    pub quiet: bool,
}

#[derive(Parser, Debug)]
pub struct RunArgs {
    /// Prompt file or "-" for stdin
    pub prompt: PathBuf,

    /// Model to use
    #[arg(short, long, default_value_t = default_model())]
    pub model: String,

    /// Variable in key=value format
    #[arg(short = 'v', long = "var", value_parser = parse_var)]
    pub vars: Vec<(String, String)>,

    /// Test cases file (JSON or JSONL), or "-" for stdin
    #[arg(short, long)]
    pub cases: Option<String>,

    /// Output format
    #[arg(short, long, default_value = "text")]
    pub output: OutputFormat,

    /// Write output to file
    #[arg(short = 'f', long)]
    pub file: Option<PathBuf>,

    /// Temperature for model
    #[arg(long, default_value = "0.7")]
    pub temperature: f32,

    /// Maximum output tokens
    #[arg(long, default_value = "1024")]
    pub max_tokens: u32,

    /// Request timeout in seconds
    #[arg(short = 't', long, default_value_t = default_timeout())]
    pub timeout: u64,

    /// Disable streaming
    #[arg(long)]
    pub no_stream: bool,
}

#[derive(Parser, Debug)]
pub struct ModelsArgs {
    /// Filter by provider
    #[arg(short, long)]
    pub provider: Option<String>,

    /// Output format
    #[arg(short, long, default_value = "text")]
    pub output: OutputFormat,
}

#[derive(Parser, Debug)]
pub struct CostArgs {
    /// Prompt file
    pub prompt: PathBuf,

    /// Model to use
    #[arg(short, long, default_value_t = default_model())]
    pub model: String,

    /// Variable in key=value format
    #[arg(short = 'v', long = "var", value_parser = parse_var)]
    pub vars: Vec<(String, String)>,

    /// Test cases file (JSON or JSONL), or "-" for stdin
    #[arg(short, long)]
    pub cases: Option<String>,

    /// Assumed max output tokens for estimation
    #[arg(long, default_value = "500")]
    pub max_tokens: u32,

    /// Output format
    #[arg(short, long, default_value = "text")]
    pub output: OutputFormat,
}

#[derive(ValueEnum, Clone, Debug, Default)]
pub enum OutputFormat {
    #[default]
    Text,
    Json,
    #[value(alias = "md")]
    Markdown,
}

/// Get default model from env or fallback
fn default_model() -> String {
    std::env::var("PROMPTFOO_LITE_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_string())
}

/// Get default parallelism from env or fallback
fn default_parallel() -> usize {
    std::env::var("PROMPTFOO_LITE_PARALLEL")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2)
}

/// Get default timeout from env or fallback
fn default_timeout() -> u64 {
    std::env::var("PROMPTFOO_LITE_TIMEOUT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60)
}

/// Parse a key=value variable
fn parse_var(s: &str) -> Result<(String, String), String> {
    let parts: Vec<&str> = s.splitn(2, '=').collect();
    if parts.len() != 2 {
        return Err(format!(
            "Invalid variable format '{}', expected key=value",
            s
        ));
    }
    Ok((parts[0].to_string(), parts[1].to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn test_parse_var_valid() {
        assert_eq!(parse_var("name=Katie"), Ok(("name".into(), "Katie".into())));
        assert_eq!(parse_var("key=val=ue"), Ok(("key".into(), "val=ue".into())));
    }

    #[test]
    fn test_parse_var_invalid() {
        assert!(parse_var("noequals").is_err());
        assert!(parse_var("").is_err());
    }

    #[test]
    fn test_compare_minimal() {
        let args = Args::try_parse_from(["pf", "compare", "p1.txt", "p2.txt"]).unwrap();
        if let Command::Compare(c) = args.command {
            assert_eq!(c.prompt_a.to_str().unwrap(), "p1.txt");
            assert_eq!(c.prompt_b.to_str().unwrap(), "p2.txt");
            assert_eq!(c.model, "gpt-4o-mini");
        } else {
            panic!("Expected Compare command");
        }
    }

    #[test]
    fn test_compare_with_vars() {
        let args = Args::try_parse_from([
            "pf", "compare", "p1.txt", "p2.txt", "-v", "a=1", "-v", "b=2",
        ])
        .unwrap();
        if let Command::Compare(c) = args.command {
            assert_eq!(c.vars.len(), 2);
            assert_eq!(c.vars[0], ("a".into(), "1".into()));
        } else {
            panic!("Expected Compare command");
        }
    }

    #[test]
    fn test_run_minimal() {
        let args = Args::try_parse_from(["pf", "run", "prompt.txt"]).unwrap();
        if let Command::Run(r) = args.command {
            assert_eq!(r.prompt.to_str().unwrap(), "prompt.txt");
        } else {
            panic!("Expected Run command");
        }
    }

    #[test]
    fn test_models() {
        let args = Args::try_parse_from(["pf", "models"]).unwrap();
        assert!(matches!(args.command, Command::Models(_)));
    }

    #[test]
    fn test_cost() {
        let args = Args::try_parse_from(["pf", "cost", "prompt.txt"]).unwrap();
        assert!(matches!(args.command, Command::Cost(_)));
    }
}
