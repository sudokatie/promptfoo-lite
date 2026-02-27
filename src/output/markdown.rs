//! Markdown output formatter for reports

use std::io::{self, Write};
use std::time::Duration;

use crate::output::text::{format_cost, format_duration};

/// Markdown-formatted comparison result
#[derive(Debug, Clone)]
pub struct MarkdownComparison {
    pub test_case: Option<String>,
    pub prompt_a: PromptData,
    pub prompt_b: PromptData,
}

/// Data for a single prompt in markdown output
#[derive(Debug, Clone)]
pub struct PromptData {
    pub name: String,
    pub response: String,
    pub tokens_in: u32,
    pub tokens_out: u32,
    pub latency: Duration,
    pub cost: f64,
}

/// Summary for markdown report
#[derive(Debug, Clone)]
pub struct MarkdownSummary {
    pub title: String,
    pub model: String,
    pub total_runs: usize,
    pub prompt_a_name: String,
    pub prompt_b_name: String,
    pub total_cost_a: f64,
    pub total_cost_b: f64,
    pub avg_latency_a: Duration,
    pub avg_latency_b: Duration,
    pub total_tokens_a: (u32, u32),
    pub total_tokens_b: (u32, u32),
}

/// Markdown output formatter
pub struct MarkdownFormatter;

impl MarkdownFormatter {
    /// Create a new markdown formatter
    pub fn new() -> Self {
        Self
    }

    /// Format a full report
    pub fn format_report(
        &self,
        summary: &MarkdownSummary,
        comparisons: &[MarkdownComparison],
    ) -> String {
        let mut output = String::new();

        // Title
        output.push_str(&format!("# {}\n\n", summary.title));

        // Metadata
        output.push_str(&format!("**Model:** {}\n\n", summary.model));
        output.push_str(&format!("**Total Runs:** {}\n\n", summary.total_runs));

        // Summary table
        output.push_str("## Summary\n\n");
        output.push_str("| Metric | ");
        output.push_str(&summary.prompt_a_name);
        output.push_str(" | ");
        output.push_str(&summary.prompt_b_name);
        output.push_str(" |\n");
        output.push_str("|--------|--------|--------|\n");

        output.push_str(&format!(
            "| Total Cost | {} | {} |\n",
            format_cost(summary.total_cost_a),
            format_cost(summary.total_cost_b)
        ));

        output.push_str(&format!(
            "| Avg Latency | {} | {} |\n",
            format_duration(summary.avg_latency_a),
            format_duration(summary.avg_latency_b)
        ));

        output.push_str(&format!(
            "| Total Tokens (in/out) | {}/{} | {}/{} |\n",
            summary.total_tokens_a.0,
            summary.total_tokens_a.1,
            summary.total_tokens_b.0,
            summary.total_tokens_b.1
        ));

        output.push('\n');

        // Comparisons
        if !comparisons.is_empty() {
            output.push_str("## Comparison Results\n\n");

            for (i, comp) in comparisons.iter().enumerate() {
                output.push_str(&self.format_comparison(i + 1, comp));
                output.push('\n');
            }
        }

        output
    }

    /// Format a single comparison
    pub fn format_comparison(&self, index: usize, comp: &MarkdownComparison) -> String {
        let mut output = String::new();

        // Header
        if let Some(ref test_case) = comp.test_case {
            output.push_str(&format!("### Run {} - {}\n\n", index, test_case));
        } else {
            output.push_str(&format!("### Run {}\n\n", index));
        }

        // Side-by-side responses
        output.push_str("| ");
        output.push_str(&comp.prompt_a.name);
        output.push_str(" | ");
        output.push_str(&comp.prompt_b.name);
        output.push_str(" |\n");
        output.push_str("|--------|--------|\n");

        // Response content (escape pipe characters)
        let response_a = escape_markdown(&comp.prompt_a.response);
        let response_b = escape_markdown(&comp.prompt_b.response);
        output.push_str(&format!("| {} | {} |\n", response_a, response_b));

        // Metrics row
        let metrics_a = format!(
            "{} tokens, {}, {}",
            comp.prompt_a.tokens_in + comp.prompt_a.tokens_out,
            format_duration(comp.prompt_a.latency),
            format_cost(comp.prompt_a.cost)
        );
        let metrics_b = format!(
            "{} tokens, {}, {}",
            comp.prompt_b.tokens_in + comp.prompt_b.tokens_out,
            format_duration(comp.prompt_b.latency),
            format_cost(comp.prompt_b.cost)
        );
        output.push_str(&format!("| {} | {} |\n", metrics_a, metrics_b));

        output
    }

    /// Write report to stdout
    pub fn write_report(
        &self,
        summary: &MarkdownSummary,
        comparisons: &[MarkdownComparison],
    ) -> io::Result<()> {
        let output = self.format_report(summary, comparisons);
        io::stdout().write_all(output.as_bytes())
    }
}

impl Default for MarkdownFormatter {
    fn default() -> Self {
        Self::new()
    }
}

/// Escape markdown special characters
fn escape_markdown(text: &str) -> String {
    text.replace('|', "\\|")
        .replace('\n', "<br>")
        .replace('*', "\\*")
        .replace('_', "\\_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_markdown_pipe() {
        assert_eq!(escape_markdown("a|b"), "a\\|b");
    }

    #[test]
    fn test_escape_markdown_newline() {
        assert_eq!(escape_markdown("a\nb"), "a<br>b");
    }

    #[test]
    fn test_escape_markdown_asterisk() {
        assert_eq!(escape_markdown("*bold*"), "\\*bold\\*");
    }

    #[test]
    fn test_format_comparison() {
        let formatter = MarkdownFormatter::new();
        let comp = MarkdownComparison {
            test_case: Some("Test 1".into()),
            prompt_a: PromptData {
                name: "Prompt A".into(),
                response: "Hello!".into(),
                tokens_in: 10,
                tokens_out: 5,
                latency: Duration::from_millis(100),
                cost: 0.001,
            },
            prompt_b: PromptData {
                name: "Prompt B".into(),
                response: "Hi there!".into(),
                tokens_in: 10,
                tokens_out: 8,
                latency: Duration::from_millis(120),
                cost: 0.0012,
            },
        };

        let output = formatter.format_comparison(1, &comp);
        assert!(output.contains("Run 1 - Test 1"));
        assert!(output.contains("Prompt A"));
        assert!(output.contains("Prompt B"));
        assert!(output.contains("Hello!"));
    }

    #[test]
    fn test_format_comparison_no_test_case() {
        let formatter = MarkdownFormatter::new();
        let comp = MarkdownComparison {
            test_case: None,
            prompt_a: PromptData {
                name: "A".into(),
                response: "R".into(),
                tokens_in: 1,
                tokens_out: 1,
                latency: Duration::from_millis(10),
                cost: 0.0,
            },
            prompt_b: PromptData {
                name: "B".into(),
                response: "R".into(),
                tokens_in: 1,
                tokens_out: 1,
                latency: Duration::from_millis(10),
                cost: 0.0,
            },
        };

        let output = formatter.format_comparison(1, &comp);
        assert!(output.contains("### Run 1\n"));
        assert!(!output.contains("Test"));
    }

    #[test]
    fn test_format_report() {
        let formatter = MarkdownFormatter::new();
        let summary = MarkdownSummary {
            title: "Prompt Comparison".into(),
            model: "gpt-4o".into(),
            total_runs: 2,
            prompt_a_name: "prompt_a.txt".into(),
            prompt_b_name: "prompt_b.txt".into(),
            total_cost_a: 0.01,
            total_cost_b: 0.008,
            avg_latency_a: Duration::from_millis(100),
            avg_latency_b: Duration::from_millis(80),
            total_tokens_a: (20, 10),
            total_tokens_b: (18, 8),
        };

        let output = formatter.format_report(&summary, &[]);
        assert!(output.contains("# Prompt Comparison"));
        assert!(output.contains("**Model:** gpt-4o"));
        assert!(output.contains("## Summary"));
        assert!(output.contains("prompt_a.txt"));
    }

    #[test]
    fn test_report_with_comparisons() {
        let formatter = MarkdownFormatter::new();
        let summary = MarkdownSummary {
            title: "Test".into(),
            model: "gpt-4".into(),
            total_runs: 1,
            prompt_a_name: "A".into(),
            prompt_b_name: "B".into(),
            total_cost_a: 0.0,
            total_cost_b: 0.0,
            avg_latency_a: Duration::from_millis(0),
            avg_latency_b: Duration::from_millis(0),
            total_tokens_a: (0, 0),
            total_tokens_b: (0, 0),
        };
        let comp = MarkdownComparison {
            test_case: None,
            prompt_a: PromptData {
                name: "A".into(),
                response: "R".into(),
                tokens_in: 1,
                tokens_out: 1,
                latency: Duration::from_millis(10),
                cost: 0.0,
            },
            prompt_b: PromptData {
                name: "B".into(),
                response: "R".into(),
                tokens_in: 1,
                tokens_out: 1,
                latency: Duration::from_millis(10),
                cost: 0.0,
            },
        };

        let output = formatter.format_report(&summary, &[comp]);
        assert!(output.contains("## Comparison Results"));
    }
}
