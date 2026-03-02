//! Command execution

use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;

use super::args::{Args, Command, CompareArgs, OutputFormat};
use crate::cases::loader as cases_loader;
use crate::error::{Error, Result};
use crate::provider::resolver;
use crate::runner::compare::{format_json, format_markdown, format_text, CompareConfig, Comparer};
use crate::runner::judge::Judge;

/// Execute the CLI command
pub async fn execute(args: Args) -> Result<()> {
    match args.command {
        Command::Compare(args) => cmd_compare(args).await,
        Command::Run(args) => cmd_run(args).await,
        Command::Models(args) => cmd_models(args).await,
        Command::Cost(args) => cmd_cost(args).await,
    }
}

/// Load test cases from file path or stdin ("-")
fn load_cases(cases_arg: &Option<String>) -> Result<Vec<crate::cases::types::TestCase>> {
    match cases_arg {
        Some(path) if path == "-" => {
            let mut content = String::new();
            std::io::stdin()
                .read_to_string(&mut content)
                .map_err(|e| Error::Input {
                    message: format!("Failed to read cases from stdin: {}", e),
                    path: None,
                    line: None,
                })?;
            cases_loader::load_content(&content)
        }
        Some(path) => {
            let content = fs::read_to_string(path).map_err(|e| Error::Input {
                message: format!("Failed to read cases file: {}", e),
                path: Some(PathBuf::from(path)),
                line: None,
            })?;
            cases_loader::load_content(&content)
        }
        None => Ok(vec![]),
    }
}

async fn cmd_compare(args: CompareArgs) -> Result<()> {
    // Load prompts (get raw text, not parsed)
    let prompt_a = fs::read_to_string(&args.prompt_a).map_err(|e| Error::Input {
        message: format!("Failed to read prompt file: {}", e),
        path: Some(args.prompt_a.clone()),
        line: None,
    })?;
    let prompt_b = fs::read_to_string(&args.prompt_b).map_err(|e| Error::Input {
        message: format!("Failed to read prompt file: {}", e),
        path: Some(args.prompt_b.clone()),
        line: None,
    })?;

    // Load test cases (supports "-" for stdin)
    let test_cases = if args.cases.is_some() {
        load_cases(&args.cases)?
    } else if !args.vars.is_empty() {
        // Create test cases from CLI vars if provided
        vec![crate::cases::types::TestCase {
            vars: args.vars.iter().cloned().collect(),
            expected: None,
            description: None,
            metadata: Default::default(),
        }]
    } else {
        vec![]
    };

    // Create provider
    let provider = Arc::new(resolver::create_provider(&args.model)?);

    // Configure comparison
    let config = CompareConfig {
        model: args.model.clone(),
        temperature: args.temperature,
        max_tokens: args.max_tokens,
        stream: !args.no_stream,
        show_color: !args.no_color,
        parallel: args.parallel,
        quiet: args.quiet,
    };

    // Run comparison
    let comparer = Comparer::new();
    let mut results = comparer
        .compare_parallel(provider, &prompt_a, &prompt_b, &test_cases, &config)
        .await?;

    // Run judge scoring if enabled
    if let Some(ref judge_model) = args.judge {
        // Load custom rubric if provided
        let judge = if let Some(ref rubric_path) = args.judge_rubric {
            let rubric = fs::read_to_string(rubric_path).map_err(|e| Error::Input {
                message: format!("Failed to read judge rubric file: {}", e),
                path: Some(rubric_path.clone()),
                line: None,
            })?;
            Judge::with_rubric(rubric)
        } else {
            Judge::new()
        };

        // Create provider for judge model
        let judge_provider = resolver::create_provider(judge_model)?;

        // Score each result
        if !args.quiet {
            eprintln!("Running judge evaluation with {}...", judge_model);
        }
        for result in &mut results {
            match judge
                .judge(
                    judge_provider.as_ref(),
                    judge_model,
                    &result.response_a,
                    &result.response_b,
                )
                .await
            {
                Ok(score) => {
                    result.judge_score = Some(score);
                }
                Err(e) => {
                    eprintln!("Warning: Judge failed for test case: {}", e);
                }
            }
        }
    }

    // Get prompt names from file paths
    let prompt_a_name = args
        .prompt_a
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "Prompt A".to_string());
    let prompt_b_name = args
        .prompt_b
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "Prompt B".to_string());

    // Format output
    let output = match args.output {
        OutputFormat::Text => format_text(&results, &prompt_a_name, &prompt_b_name, !args.no_color),
        OutputFormat::Json => format_json(&results, &prompt_a_name, &prompt_b_name)?,
        OutputFormat::Markdown => {
            format_markdown(&results, &prompt_a_name, &prompt_b_name, &args.model)
        }
    };

    // Write to file or stdout
    if let Some(ref file_path) = args.file {
        fs::write(file_path, &output).map_err(|e| Error::Input {
            message: format!("Failed to write output file: {}", e),
            path: Some(file_path.clone()),
            line: None,
        })?;
        if !args.quiet {
            eprintln!("Output written to {}", file_path.display());
        }
    } else {
        println!("{}", output);
    }
    Ok(())
}

async fn cmd_run(args: super::args::RunArgs) -> Result<()> {
    use crate::cost::pricing;
    use crate::output::text::format_cost;
    use crate::prompt::{parser, template};
    use crate::runner::executor::Executor;
    use crate::types::RequestConfig;
    use std::collections::HashMap;

    // Load prompt
    let prompt_content = if args.prompt.to_str() == Some("-") {
        use std::io::Read;
        let mut content = String::new();
        std::io::stdin()
            .read_to_string(&mut content)
            .map_err(|e| Error::Input {
                message: format!("Failed to read from stdin: {}", e),
                path: None,
                line: None,
            })?;
        content
    } else {
        fs::read_to_string(&args.prompt).map_err(|e| Error::Input {
            message: format!("Failed to read prompt file: {}", e),
            path: Some(args.prompt.clone()),
            line: None,
        })?
    };

    // Parse and render prompt with vars
    let parsed = parser::parse(&prompt_content);
    let vars: HashMap<String, String> = args.vars.iter().cloned().collect();
    let rendered = template::render(&parsed, &vars);

    // Create provider
    let provider = resolver::create_provider(&args.model)?;

    // Configure request
    let config = RequestConfig {
        temperature: args.temperature,
        max_tokens: args.max_tokens,
        stream: !args.no_stream,
        ..Default::default()
    };

    // Execute
    let executor = Executor::new();
    let response = executor
        .execute(provider.as_ref(), &args.model, &rendered.text, &config)
        .await?;

    // Calculate cost
    let pricing_info = pricing::get_pricing(provider.name(), &args.model);
    let cost = pricing_info
        .as_ref()
        .map(|p| p.calculate(response.tokens_in, response.tokens_out))
        .unwrap_or(0.0);

    // Format output
    let output = match args.output {
        OutputFormat::Text => {
            format!(
                "{}\n\n---\nTokens: {}in/{}out | Latency: {}ms | Cost: {}",
                response.content,
                response.tokens_in,
                response.tokens_out,
                response.latency.as_millis(),
                format_cost(cost)
            )
        }
        OutputFormat::Json => {
            let json = serde_json::json!({
                "response": response.content,
                "tokens_in": response.tokens_in,
                "tokens_out": response.tokens_out,
                "latency_ms": response.latency.as_millis() as u64,
                "cost_usd": cost
            });
            serde_json::to_string_pretty(&json)?
        }
        OutputFormat::Markdown => {
            format!("## Response\n\n{}\n\n---\n\n| Metric | Value |\n|--------|-------|\n| Tokens (in/out) | {}/{} |\n| Latency | {}ms |\n| Cost | {} |",
                response.content,
                response.tokens_in, response.tokens_out,
                response.latency.as_millis(),
                format_cost(cost))
        }
    };

    // Write to file or stdout
    if let Some(ref file_path) = args.file {
        fs::write(file_path, &output).map_err(|e| Error::Input {
            message: format!("Failed to write output file: {}", e),
            path: Some(file_path.clone()),
            line: None,
        })?;
        eprintln!("Output written to {}", file_path.display());
    } else {
        println!("{}", output);
    }

    Ok(())
}

async fn cmd_models(args: super::args::ModelsArgs) -> Result<()> {
    use crate::cost::pricing;

    let models = pricing::list_models();

    // Filter by provider if specified
    let filtered: Vec<_> = if let Some(ref provider) = args.provider {
        models.iter().filter(|(p, _, _)| p == provider).collect()
    } else {
        models.iter().collect()
    };

    match args.output {
        OutputFormat::Text => {
            println!(
                "{:<15} {:<30} {:>15} {:>15}",
                "Provider", "Model", "Input $/1M", "Output $/1M"
            );
            println!("{:-<15} {:-<30} {:-<15} {:-<15}", "", "", "", "");
            for (provider, model, pricing_info) in &filtered {
                println!(
                    "{:<15} {:<30} {:>15.4} {:>15.4}",
                    provider,
                    model,
                    pricing_info.input_per_million,
                    pricing_info.output_per_million
                );
            }
            println!("\nTotal: {} models", filtered.len());
        }
        OutputFormat::Json => {
            let output: Vec<_> = filtered
                .iter()
                .map(|(provider, model, pricing_info)| {
                    serde_json::json!({
                        "provider": provider,
                        "model": model,
                        "input_per_million": pricing_info.input_per_million,
                        "output_per_million": pricing_info.output_per_million
                    })
                })
                .collect();
            println!("{}", serde_json::to_string_pretty(&output)?);
        }
        OutputFormat::Markdown => {
            println!("# Available Models\n");
            println!("| Provider | Model | Input $/1M | Output $/1M |");
            println!("|----------|-------|------------|-------------|");
            for (provider, model, pricing_info) in &filtered {
                println!(
                    "| {} | {} | ${:.4} | ${:.4} |",
                    provider,
                    model,
                    pricing_info.input_per_million,
                    pricing_info.output_per_million
                );
            }
        }
    }

    Ok(())
}

async fn cmd_cost(args: super::args::CostArgs) -> Result<()> {
    use crate::cost::estimator::Estimator;
    use crate::output::text::format_cost;
    use crate::prompt::{parser, template};
    use std::collections::HashMap;

    // Load prompt
    let prompt_content = fs::read_to_string(&args.prompt).map_err(|e| Error::Input {
        message: format!("Failed to read prompt file: {}", e),
        path: Some(args.prompt.clone()),
        line: None,
    })?;

    // Load test cases if provided (supports "-" for stdin)
    let test_cases = load_cases(&args.cases)?;

    // Parse prompt template
    let parsed = parser::parse(&prompt_content);

    // Build list of rendered prompts
    let prompts: Vec<String> = if test_cases.is_empty() {
        let vars: HashMap<String, String> = args.vars.iter().cloned().collect();
        let rendered = template::render(&parsed, &vars);
        vec![rendered.text]
    } else {
        test_cases
            .iter()
            .map(|case| {
                let mut vars: HashMap<String, String> = case.vars.clone();
                // Add CLI vars (they override case vars)
                for (k, v) in &args.vars {
                    vars.insert(k.clone(), v.clone());
                }
                template::render(&parsed, &vars).text
            })
            .collect()
    };

    // Estimate costs
    let estimator = Estimator::new();
    let batch = estimator.estimate_batch(&prompts, &args.model, 1024);

    // Output
    match args.output {
        OutputFormat::Text => {
            println!("Cost Estimate for: {}", args.model);
            println!("{:-<50}", "");
            println!("Prompts: {}", batch.count);
            println!("Total input tokens: {}", batch.total_input_tokens);
            println!("Max output tokens (per prompt): 1024");
            println!();
            println!("Estimated cost:");
            println!(
                "  Minimum (input only): {}",
                format_cost(batch.total_min_cost)
            );
            println!(
                "  Maximum (with output): {}",
                format_cost(batch.total_max_cost)
            );

            if batch
                .estimates
                .first()
                .and_then(|e| e.pricing.as_ref())
                .is_none()
            {
                println!(
                    "\nNote: No pricing data available for model '{}'",
                    args.model
                );
            }
        }
        OutputFormat::Json => {
            let output = serde_json::json!({
                "model": args.model,
                "prompts": batch.count,
                "total_input_tokens": batch.total_input_tokens,
                "total_estimated_output_tokens": batch.total_estimated_output_tokens,
                "min_cost_usd": batch.total_min_cost,
                "max_cost_usd": batch.total_max_cost,
                "has_pricing": batch.estimates.first().and_then(|e| e.pricing.as_ref()).is_some()
            });
            println!("{}", serde_json::to_string_pretty(&output)?);
        }
        OutputFormat::Markdown => {
            println!("# Cost Estimate\n");
            println!("**Model:** {}\n", args.model);
            println!("| Metric | Value |");
            println!("|--------|-------|");
            println!("| Prompts | {} |", batch.count);
            println!("| Total input tokens | {} |", batch.total_input_tokens);
            println!(
                "| Max output tokens | {} |",
                batch.total_estimated_output_tokens
            );
            println!(
                "| Min cost (input only) | {} |",
                format_cost(batch.total_min_cost)
            );
            println!(
                "| Max cost (with output) | {} |",
                format_cost(batch.total_max_cost)
            );
        }
    }

    Ok(())
}
