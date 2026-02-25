//! promptfoo-lite CLI entry point

use clap::Parser;
use promptfoo_lite::cli::{args::Args, commands};

#[tokio::main]
async fn main() {
    let args = Args::parse();
    if let Err(e) = commands::execute(args).await {
        eprintln!("Error: {e}");
        std::process::exit(e.exit_code());
    }
}
