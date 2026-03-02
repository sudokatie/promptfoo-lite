//! Prompt comparison logic

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use futures::stream::{self, StreamExt};
use tokio::sync::Semaphore;

use crate::cases::types::TestCase;
use crate::cost::pricing;
use crate::cost::tracker::CostTracker;
use crate::error::Result;
use crate::output::json::{
    JsonComparisonResult, JsonFormatter, JsonSummary, PromptResult, SummaryStats,
};
use crate::output::markdown::{MarkdownComparison, MarkdownFormatter, MarkdownSummary, PromptData};
use crate::output::progress::Progress;
use crate::output::text::{ComparisonRow, ComparisonSummary, TextConfig, TextFormatter};
use crate::prompt::{parser, template};
use crate::provider::Provider;
use crate::runner::executor::{Executor, ExecutorConfig};
use crate::runner::judge::JudgeScore;
use crate::types::RequestConfig;

/// Configuration for comparison run
#[derive(Debug, Clone)]
pub struct CompareConfig {
    pub model: String,
    pub temperature: f32,
    pub max_tokens: u32,
    pub stream: bool,
    pub show_color: bool,
    pub parallel: usize,
    pub quiet: bool,
}

impl Default for CompareConfig {
    fn default() -> Self {
        Self {
            model: "gpt-4o-mini".to_string(),
            temperature: 0.7,
            max_tokens: 1024,
            stream: true,
            show_color: true,
            parallel: 2,
            quiet: false,
        }
    }
}

/// Result of a single comparison
#[derive(Debug, Clone)]
pub struct CompareResult {
    pub test_case: Option<String>,
    pub prompt_a: String,
    pub prompt_b: String,
    pub response_a: String,
    pub response_b: String,
    pub tokens_a: (u32, u32),
    pub tokens_b: (u32, u32),
    pub latency_a: Duration,
    pub latency_b: Duration,
    pub cost_a: f64,
    pub cost_b: f64,
    pub judge_score: Option<JudgeScore>,
}

/// Comparison runner
pub struct Comparer {
    executor: Executor,
    cost_tracker: Arc<CostTracker>,
}

impl Comparer {
    /// Create a new comparer
    pub fn new() -> Self {
        let cost_tracker = Arc::new(CostTracker::new());
        let executor = Executor::with_config(ExecutorConfig::default())
            .with_cost_tracker(cost_tracker.clone());

        Self {
            executor,
            cost_tracker,
        }
    }

    /// Run comparison between two prompts
    pub async fn compare(
        &self,
        provider: &dyn Provider,
        prompt_a_template: &str,
        prompt_b_template: &str,
        test_cases: &[TestCase],
        config: &CompareConfig,
    ) -> Result<Vec<CompareResult>> {
        let parsed_a = parser::parse(prompt_a_template);
        let parsed_b = parser::parse(prompt_b_template);

        let request_config = RequestConfig {
            temperature: config.temperature,
            max_tokens: config.max_tokens,
            stream: config.stream,
            ..Default::default()
        };

        let mut results = Vec::new();

        // If no test cases, run with empty vars
        let cases: Vec<TestCase> = if test_cases.is_empty() {
            vec![TestCase::default()]
        } else {
            test_cases.to_vec()
        };

        for case in &cases {
            let vars: HashMap<String, String> = case.vars.clone();

            // Render prompts
            let rendered_a = template::render(&parsed_a, &vars);
            let rendered_b = template::render(&parsed_b, &vars);

            // Execute both prompts
            let response_a = self
                .executor
                .execute(provider, &config.model, &rendered_a.text, &request_config)
                .await?;

            let response_b = self
                .executor
                .execute(provider, &config.model, &rendered_b.text, &request_config)
                .await?;

            // Calculate costs
            let pricing = pricing::get_pricing(provider.name(), &config.model);
            let cost_a = pricing
                .as_ref()
                .map(|p| p.calculate(response_a.tokens_in, response_a.tokens_out))
                .unwrap_or(0.0);
            let cost_b = pricing
                .as_ref()
                .map(|p| p.calculate(response_b.tokens_in, response_b.tokens_out))
                .unwrap_or(0.0);

            results.push(CompareResult {
                test_case: case.description.clone(),
                prompt_a: rendered_a.text,
                prompt_b: rendered_b.text,
                response_a: response_a.content,
                response_b: response_b.content,
                tokens_a: (response_a.tokens_in, response_a.tokens_out),
                tokens_b: (response_b.tokens_in, response_b.tokens_out),
                latency_a: response_a.latency,
                latency_b: response_b.latency,
                cost_a,
                cost_b,
                judge_score: None,
            });
        }

        Ok(results)
    }

    /// Run comparison with parallel execution
    pub async fn compare_parallel(
        &self,
        provider: Arc<Box<dyn Provider + Send + Sync>>,
        prompt_a_template: &str,
        prompt_b_template: &str,
        test_cases: &[TestCase],
        config: &CompareConfig,
    ) -> Result<Vec<CompareResult>> {
        let parsed_a = parser::parse(prompt_a_template);
        let parsed_b = parser::parse(prompt_b_template);

        let request_config = RequestConfig {
            temperature: config.temperature,
            max_tokens: config.max_tokens,
            stream: config.stream,
            ..Default::default()
        };

        // If no test cases, run with empty vars
        let cases: Vec<TestCase> = if test_cases.is_empty() {
            vec![TestCase::default()]
        } else {
            test_cases.to_vec()
        };

        let total_tasks = cases.len() * 2; // 2 prompts per case
        let semaphore = Arc::new(Semaphore::new(config.parallel));
        let cost_tracker = self.cost_tracker.clone();
        let model = config.model.clone();

        // Progress display
        let progress = if !config.quiet {
            Some(Arc::new(Progress::new(total_tasks, cost_tracker.clone())))
        } else {
            None
        };

        // Build tasks for parallel execution
        let tasks: Vec<_> = cases
            .iter()
            .enumerate()
            .map(|(idx, case)| {
                let vars: HashMap<String, String> = case.vars.clone();
                let rendered_a = template::render(&parsed_a, &vars);
                let rendered_b = template::render(&parsed_b, &vars);
                let provider = provider.clone();
                let semaphore = semaphore.clone();
                let request_config = request_config.clone();
                let model = model.clone();
                let cost_tracker = cost_tracker.clone();
                let progress = progress.clone();
                let description = case.description.clone();

                async move {
                    // Acquire semaphore permit for rate limiting
                    let _permit = semaphore.acquire().await.unwrap();

                    // Execute both prompts (could be parallelized further)
                    let executor = Executor::with_config(ExecutorConfig::default())
                        .with_cost_tracker(cost_tracker.clone());

                    let response_a = executor
                        .execute(
                            provider.as_ref().as_ref(),
                            &model,
                            &rendered_a.text,
                            &request_config,
                        )
                        .await?;

                    if let Some(ref p) = progress {
                        p.tick();
                    }

                    let response_b = executor
                        .execute(
                            provider.as_ref().as_ref(),
                            &model,
                            &rendered_b.text,
                            &request_config,
                        )
                        .await?;

                    if let Some(ref p) = progress {
                        p.tick();
                    }

                    // Calculate costs
                    let pricing = pricing::get_pricing(provider.name(), &model);
                    let cost_a = pricing
                        .as_ref()
                        .map(|p| p.calculate(response_a.tokens_in, response_a.tokens_out))
                        .unwrap_or(0.0);
                    let cost_b = pricing
                        .as_ref()
                        .map(|p| p.calculate(response_b.tokens_in, response_b.tokens_out))
                        .unwrap_or(0.0);

                    Ok::<(usize, CompareResult), crate::error::Error>((
                        idx,
                        CompareResult {
                            test_case: description,
                            prompt_a: rendered_a.text,
                            prompt_b: rendered_b.text,
                            response_a: response_a.content,
                            response_b: response_b.content,
                            tokens_a: (response_a.tokens_in, response_a.tokens_out),
                            tokens_b: (response_b.tokens_in, response_b.tokens_out),
                            latency_a: response_a.latency,
                            latency_b: response_b.latency,
                            cost_a,
                            cost_b,
                            judge_score: None,
                        },
                    ))
                }
            })
            .collect();

        // Execute all tasks with parallelism
        let mut indexed_results: Vec<(usize, CompareResult)> = stream::iter(tasks)
            .buffer_unordered(config.parallel)
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .collect::<Result<Vec<_>>>()?;

        // Finish progress display
        if let Some(ref p) = progress {
            p.finish();
        }

        // Sort by original index to maintain order
        indexed_results.sort_by_key(|(idx, _)| *idx);
        let results: Vec<CompareResult> = indexed_results.into_iter().map(|(_, r)| r).collect();

        Ok(results)
    }

    /// Get cost tracker summary
    pub fn cost_summary(&self) -> crate::cost::tracker::CostSummary {
        self.cost_tracker.summary()
    }
}

impl Default for Comparer {
    fn default() -> Self {
        Self::new()
    }
}

/// Format comparison results as text
pub fn format_text(
    results: &[CompareResult],
    prompt_a_name: &str,
    prompt_b_name: &str,
    show_color: bool,
) -> String {
    let config = TextConfig {
        color: show_color,
        ..Default::default()
    };
    let formatter = TextFormatter::with_config(config);
    let mut output = String::new();

    for result in results {
        let row = ComparisonRow {
            prompt_a: prompt_a_name.to_string(),
            prompt_b: prompt_b_name.to_string(),
            response_a: result.response_a.clone(),
            response_b: result.response_b.clone(),
            tokens_a: result.tokens_a,
            tokens_b: result.tokens_b,
            latency_a: result.latency_a,
            latency_b: result.latency_b,
            cost_a: result.cost_a,
            cost_b: result.cost_b,
            test_case: result.test_case.clone(),
            judge_score: result.judge_score.clone(),
        };
        output.push_str(&formatter.format_comparison(&row));
        output.push('\n');
    }

    // Summary
    let summary = build_summary(results, prompt_a_name, prompt_b_name);
    output.push_str(&formatter.format_summary(&summary));

    output
}

/// Format comparison results as JSON
pub fn format_json(
    results: &[CompareResult],
    prompt_a_name: &str,
    prompt_b_name: &str,
) -> Result<String> {
    let formatter = JsonFormatter::new();

    let json_results: Vec<JsonComparisonResult> = results
        .iter()
        .map(|r| JsonComparisonResult {
            test_case: r.test_case.clone(),
            prompt_a: PromptResult {
                prompt: r.prompt_a.clone(),
                response: r.response_a.clone(),
                tokens_in: r.tokens_a.0,
                tokens_out: r.tokens_a.1,
                latency_ms: r.latency_a.as_millis() as u64,
                cost_usd: r.cost_a,
            },
            prompt_b: PromptResult {
                prompt: r.prompt_b.clone(),
                response: r.response_b.clone(),
                tokens_in: r.tokens_b.0,
                tokens_out: r.tokens_b.1,
                latency_ms: r.latency_b.as_millis() as u64,
                cost_usd: r.cost_b,
            },
        })
        .collect();

    let (
        total_cost_a,
        total_cost_b,
        total_latency_a,
        total_latency_b,
        total_tokens_a,
        total_tokens_b,
    ) = aggregate_results(results);

    let summary = JsonSummary {
        total_runs: results.len(),
        prompt_a: SummaryStats {
            name: prompt_a_name.to_string(),
            total_cost_usd: total_cost_a,
            avg_latency_ms: if results.is_empty() {
                0
            } else {
                (total_latency_a.as_millis() / results.len() as u128) as u64
            },
            total_tokens_in: total_tokens_a.0,
            total_tokens_out: total_tokens_a.1,
        },
        prompt_b: SummaryStats {
            name: prompt_b_name.to_string(),
            total_cost_usd: total_cost_b,
            avg_latency_ms: if results.is_empty() {
                0
            } else {
                (total_latency_b.as_millis() / results.len() as u128) as u64
            },
            total_tokens_in: total_tokens_b.0,
            total_tokens_out: total_tokens_b.1,
        },
        results: json_results,
    };

    formatter
        .format_results(&summary)
        .map_err(crate::error::Error::Json)
}

/// Format comparison results as markdown
pub fn format_markdown(
    results: &[CompareResult],
    prompt_a_name: &str,
    prompt_b_name: &str,
    model: &str,
) -> String {
    let formatter = MarkdownFormatter::new();

    let comparisons: Vec<MarkdownComparison> = results
        .iter()
        .map(|r| MarkdownComparison {
            test_case: r.test_case.clone(),
            prompt_a: PromptData {
                name: prompt_a_name.to_string(),
                response: r.response_a.clone(),
                tokens_in: r.tokens_a.0,
                tokens_out: r.tokens_a.1,
                latency: r.latency_a,
                cost: r.cost_a,
            },
            prompt_b: PromptData {
                name: prompt_b_name.to_string(),
                response: r.response_b.clone(),
                tokens_in: r.tokens_b.0,
                tokens_out: r.tokens_b.1,
                latency: r.latency_b,
                cost: r.cost_b,
            },
        })
        .collect();

    let (
        total_cost_a,
        total_cost_b,
        total_latency_a,
        total_latency_b,
        total_tokens_a,
        total_tokens_b,
    ) = aggregate_results(results);

    let summary = MarkdownSummary {
        title: "Prompt Comparison Report".to_string(),
        model: model.to_string(),
        total_runs: results.len(),
        prompt_a_name: prompt_a_name.to_string(),
        prompt_b_name: prompt_b_name.to_string(),
        total_cost_a,
        total_cost_b,
        avg_latency_a: if results.is_empty() {
            Duration::ZERO
        } else {
            total_latency_a / results.len() as u32
        },
        avg_latency_b: if results.is_empty() {
            Duration::ZERO
        } else {
            total_latency_b / results.len() as u32
        },
        total_tokens_a,
        total_tokens_b,
    };

    formatter.format_report(&summary, &comparisons)
}

fn build_summary(
    results: &[CompareResult],
    prompt_a_name: &str,
    prompt_b_name: &str,
) -> ComparisonSummary {
    let (
        total_cost_a,
        total_cost_b,
        total_latency_a,
        total_latency_b,
        total_tokens_a,
        total_tokens_b,
    ) = aggregate_results(results);

    ComparisonSummary {
        total_runs: results.len(),
        prompt_a_name: prompt_a_name.to_string(),
        prompt_b_name: prompt_b_name.to_string(),
        total_cost_a,
        total_cost_b,
        avg_latency_a: if results.is_empty() {
            Duration::ZERO
        } else {
            total_latency_a / results.len() as u32
        },
        avg_latency_b: if results.is_empty() {
            Duration::ZERO
        } else {
            total_latency_b / results.len() as u32
        },
        total_tokens_a,
        total_tokens_b,
    }
}

fn aggregate_results(
    results: &[CompareResult],
) -> (f64, f64, Duration, Duration, (u32, u32), (u32, u32)) {
    let mut total_cost_a = 0.0;
    let mut total_cost_b = 0.0;
    let mut total_latency_a = Duration::ZERO;
    let mut total_latency_b = Duration::ZERO;
    let mut total_tokens_a = (0u32, 0u32);
    let mut total_tokens_b = (0u32, 0u32);

    for r in results {
        total_cost_a += r.cost_a;
        total_cost_b += r.cost_b;
        total_latency_a += r.latency_a;
        total_latency_b += r.latency_b;
        total_tokens_a.0 += r.tokens_a.0;
        total_tokens_a.1 += r.tokens_a.1;
        total_tokens_b.0 += r.tokens_b.0;
        total_tokens_b.1 += r.tokens_b.1;
    }

    (
        total_cost_a,
        total_cost_b,
        total_latency_a,
        total_latency_b,
        total_tokens_a,
        total_tokens_b,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compare_config_default() {
        let config = CompareConfig::default();
        assert_eq!(config.model, "gpt-4o-mini");
        assert_eq!(config.temperature, 0.7);
        assert!(config.show_color);
    }

    #[test]
    fn test_aggregate_empty() {
        let (c_a, c_b, l_a, l_b, t_a, t_b) = aggregate_results(&[]);
        assert_eq!(c_a, 0.0);
        assert_eq!(c_b, 0.0);
        assert_eq!(l_a, Duration::ZERO);
        assert_eq!(l_b, Duration::ZERO);
        assert_eq!(t_a, (0, 0));
        assert_eq!(t_b, (0, 0));
    }

    #[test]
    fn test_aggregate_results() {
        let results = vec![
            CompareResult {
                test_case: None,
                prompt_a: "a".into(),
                prompt_b: "b".into(),
                response_a: "r".into(),
                response_b: "r".into(),
                tokens_a: (10, 5),
                tokens_b: (8, 4),
                latency_a: Duration::from_millis(100),
                latency_b: Duration::from_millis(80),
                cost_a: 0.001,
                cost_b: 0.0008,
                judge_score: None,
            },
            CompareResult {
                test_case: None,
                prompt_a: "a".into(),
                prompt_b: "b".into(),
                response_a: "r".into(),
                response_b: "r".into(),
                tokens_a: (10, 5),
                tokens_b: (8, 4),
                latency_a: Duration::from_millis(100),
                latency_b: Duration::from_millis(80),
                cost_a: 0.001,
                cost_b: 0.0008,
                judge_score: None,
            },
        ];

        let (c_a, c_b, l_a, l_b, t_a, t_b) = aggregate_results(&results);
        assert_eq!(c_a, 0.002);
        assert_eq!(c_b, 0.0016);
        assert_eq!(l_a, Duration::from_millis(200));
        assert_eq!(l_b, Duration::from_millis(160));
        assert_eq!(t_a, (20, 10));
        assert_eq!(t_b, (16, 8));
    }

    #[test]
    fn test_build_summary() {
        let results = vec![CompareResult {
            test_case: Some("Test 1".into()),
            prompt_a: "a".into(),
            prompt_b: "b".into(),
            response_a: "Hello".into(),
            response_b: "Hi".into(),
            tokens_a: (10, 5),
            tokens_b: (8, 4),
            latency_a: Duration::from_millis(100),
            latency_b: Duration::from_millis(80),
            cost_a: 0.001,
            cost_b: 0.0008,
            judge_score: None,
        }];

        let summary = build_summary(&results, "Prompt A", "Prompt B");
        assert_eq!(summary.total_runs, 1);
        assert_eq!(summary.prompt_a_name, "Prompt A");
        assert_eq!(summary.total_cost_a, 0.001);
    }

    #[test]
    fn test_format_text_basic() {
        let results = vec![CompareResult {
            test_case: None,
            prompt_a: "a".into(),
            prompt_b: "b".into(),
            response_a: "Hello".into(),
            response_b: "Hi".into(),
            tokens_a: (10, 5),
            tokens_b: (8, 4),
            latency_a: Duration::from_millis(100),
            latency_b: Duration::from_millis(80),
            cost_a: 0.001,
            cost_b: 0.0008,
            judge_score: None,
        }];

        let output = format_text(&results, "A", "B", false);
        assert!(output.contains("Hello"));
        assert!(output.contains("Summary"));
    }

    #[test]
    fn test_format_json_basic() {
        let results = vec![CompareResult {
            test_case: None,
            prompt_a: "a".into(),
            prompt_b: "b".into(),
            response_a: "Hello".into(),
            response_b: "Hi".into(),
            tokens_a: (10, 5),
            tokens_b: (8, 4),
            latency_a: Duration::from_millis(100),
            latency_b: Duration::from_millis(80),
            cost_a: 0.001,
            cost_b: 0.0008,
            judge_score: None,
        }];

        let output = format_json(&results, "A", "B").unwrap();
        assert!(output.contains("total_runs"));
        assert!(output.contains("Hello"));
    }

    #[test]
    fn test_format_markdown_basic() {
        let results = vec![CompareResult {
            test_case: None,
            prompt_a: "a".into(),
            prompt_b: "b".into(),
            response_a: "Hello".into(),
            response_b: "Hi".into(),
            tokens_a: (10, 5),
            tokens_b: (8, 4),
            latency_a: Duration::from_millis(100),
            latency_b: Duration::from_millis(80),
            cost_a: 0.001,
            cost_b: 0.0008,
            judge_score: None,
        }];

        let output = format_markdown(&results, "A", "B", "gpt-4o");
        assert!(output.contains("# Prompt Comparison Report"));
        assert!(output.contains("gpt-4o"));
    }

    #[test]
    fn test_comparer_default() {
        let comparer = Comparer::default();
        let summary = comparer.cost_summary();
        assert_eq!(summary.requests, 0);
    }
}
