//! Command execution

use super::args::{Args, Command};
use crate::error::{Error, Result};

/// Execute the CLI command
pub async fn execute(args: Args) -> Result<()> {
    match args.command {
        Command::Compare(args) => cmd_compare(args).await,
        Command::Run(args) => cmd_run(args).await,
        Command::Models(args) => cmd_models(args).await,
        Command::Cost(args) => cmd_cost(args).await,
    }
}

async fn cmd_compare(_args: super::args::CompareArgs) -> Result<()> {
    Err(Error::NotImplemented("compare command".into()))
}

async fn cmd_run(_args: super::args::RunArgs) -> Result<()> {
    Err(Error::NotImplemented("run command".into()))
}

async fn cmd_models(_args: super::args::ModelsArgs) -> Result<()> {
    Err(Error::NotImplemented("models command".into()))
}

async fn cmd_cost(_args: super::args::CostArgs) -> Result<()> {
    Err(Error::NotImplemented("cost command".into()))
}
