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
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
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
    #[arg(short, long, default_value = "gpt-4o-mini")]
    pub model: String,

    /// Variable in key=value format
    #[arg(short = 'V', long = "var", value_parser = parse_var)]
    pub vars: Vec<(String, String)>,

    /// Test cases file (JSON or JSONL)
    #[arg(short, long)]
    pub cases: Option<PathBuf>,

    /// Output format
    #[arg(short, long, default_value = "text")]
    pub output: OutputFormat,

    /// Use LLM as judge to score outputs
    #[arg(long)]
    pub judge: bool,

    /// Model to use for judging
    #[arg(long, default_value = "gpt-4o")]
    pub judge_model: String,

    /// Temperature for model
    #[arg(short, long, default_value = "0.7")]
    pub temperature: f32,

    /// Maximum output tokens
    #[arg(long, default_value = "1024")]
    pub max_tokens: u32,

    /// Disable streaming
    #[arg(long)]
    pub no_stream: bool,

    /// Disable color output
    #[arg(long)]
    pub no_color: bool,

    /// Number of concurrent requests
    #[arg(short = 'C', long, default_value = "3")]
    pub concurrency: usize,
}

#[derive(Parser, Debug)]
pub struct RunArgs {
    /// Prompt file or "-" for stdin
    pub prompt: PathBuf,

    /// Model to use
    #[arg(short, long, default_value = "gpt-4o-mini")]
    pub model: String,

    /// Variable in key=value format
    #[arg(short = 'V', long = "var", value_parser = parse_var)]
    pub vars: Vec<(String, String)>,

    /// Output format
    #[arg(short, long, default_value = "text")]
    pub output: OutputFormat,

    /// Temperature for model
    #[arg(short, long, default_value = "0.7")]
    pub temperature: f32,

    /// Maximum output tokens
    #[arg(long, default_value = "1024")]
    pub max_tokens: u32,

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
    #[arg(short, long, default_value = "gpt-4o-mini")]
    pub model: String,

    /// Variable in key=value format
    #[arg(short = 'V', long = "var", value_parser = parse_var)]
    pub vars: Vec<(String, String)>,

    /// Test cases file
    #[arg(short, long)]
    pub cases: Option<PathBuf>,

    /// Output format
    #[arg(short, long, default_value = "text")]
    pub output: OutputFormat,
}

#[derive(ValueEnum, Clone, Debug, Default)]
pub enum OutputFormat {
    #[default]
    Text,
    Json,
    Markdown,
}

/// Parse a key=value variable
fn parse_var(s: &str) -> Result<(String, String), String> {
    let parts: Vec<&str> = s.splitn(2, '=').collect();
    if parts.len() != 2 {
        return Err(format!("Invalid variable format '{}', expected key=value", s));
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
            "pf", "compare", "p1.txt", "p2.txt",
            "--var", "a=1", "--var", "b=2"
        ]).unwrap();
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
