//! Text/table output formatter for terminal display

use std::io::{self, Write};
use std::time::Duration;

use colored::Colorize;

use crate::runner::judge::{JudgeScore, Winner};

/// Configuration for text output
#[derive(Debug, Clone)]
pub struct TextConfig {
    /// Enable colors in output
    pub color: bool,
    /// Maximum width for response columns
    pub max_width: usize,
    /// Show cost information
    pub show_cost: bool,
    /// Show latency information
    pub show_latency: bool,
}

impl Default for TextConfig {
    fn default() -> Self {
        Self {
            color: true,
            max_width: 60,
            show_cost: true,
            show_latency: true,
        }
    }
}

/// A single comparison result for display
#[derive(Debug, Clone)]
pub struct ComparisonRow {
    pub prompt_a: String,
    pub prompt_b: String,
    pub response_a: String,
    pub response_b: String,
    pub tokens_a: (u32, u32), // (in, out)
    pub tokens_b: (u32, u32),
    pub latency_a: Duration,
    pub latency_b: Duration,
    pub cost_a: f64,
    pub cost_b: f64,
    pub test_case: Option<String>,
    pub judge_score: Option<JudgeScore>,
}

/// Summary statistics for a comparison run
#[derive(Debug, Clone)]
pub struct ComparisonSummary {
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

/// Text output formatter
pub struct TextFormatter {
    config: TextConfig,
}

impl TextFormatter {
    /// Create a new text formatter with default config
    pub fn new() -> Self {
        Self {
            config: TextConfig::default(),
        }
    }

    /// Create with custom config
    pub fn with_config(config: TextConfig) -> Self {
        Self { config }
    }

    /// Format a comparison result
    pub fn format_comparison(&self, row: &ComparisonRow) -> String {
        let mut output = String::new();

        // Test case header if present
        if let Some(ref test_case) = row.test_case {
            output.push_str(&self.styled("Test Case: ", Style::Header));
            output.push_str(test_case);
            output.push('\n');
        }

        // Two-column layout
        let width = self.config.max_width;
        let sep = "  |  ";

        // Header row
        output.push_str(&self.styled(&format!("{:<width$}", "Prompt A"), Style::Header));
        output.push_str(sep);
        output.push_str(&self.styled(&format!("{:<width$}", "Prompt B"), Style::Header));
        output.push('\n');

        // Divider
        output.push_str(&"-".repeat(width));
        output.push_str(sep);
        output.push_str(&"-".repeat(width));
        output.push('\n');

        // Response content (wrapped)
        let lines_a = wrap_text(&row.response_a, width);
        let lines_b = wrap_text(&row.response_b, width);
        let max_lines = lines_a.len().max(lines_b.len());

        for i in 0..max_lines {
            let line_a = lines_a.get(i).map(|s| s.as_str()).unwrap_or("");
            let line_b = lines_b.get(i).map(|s| s.as_str()).unwrap_or("");
            output.push_str(&format!("{:<width$}{sep}{:<width$}\n", line_a, line_b));
        }

        // Metrics row
        if self.config.show_latency || self.config.show_cost {
            output.push('\n');
            let metrics_a = self.format_metrics(row.tokens_a, row.latency_a, row.cost_a);
            let metrics_b = self.format_metrics(row.tokens_b, row.latency_b, row.cost_b);
            output.push_str(&format!("{:<width$}{sep}{:<width$}\n", metrics_a, metrics_b));
        }

        // Judge score row if present
        if let Some(ref judge) = row.judge_score {
            output.push('\n');
            let winner_label = match judge.winner {
                Winner::A => self.styled("Winner: A", Style::Success),
                Winner::B => self.styled("Winner: B", Style::Success),
                Winner::Tie => self.styled("Tie", Style::Dim),
            };
            output.push_str(&format!(
                "Judge: {} (score: {})\n",
                winner_label, judge.score
            ));
            if !judge.explanation.is_empty() {
                output.push_str(&format!("Reason: {}\n", judge.explanation));
            }
        }

        output
    }

    /// Format a summary
    pub fn format_summary(&self, summary: &ComparisonSummary) -> String {
        let mut output = String::new();

        output.push_str(&self.styled("\n=== Summary ===\n", Style::Header));
        output.push_str(&format!("Total runs: {}\n", summary.total_runs));
        output.push('\n');

        // Comparison table
        output.push_str(&format!(
            "{:<20} {:>15} {:>15}\n",
            "", &summary.prompt_a_name, &summary.prompt_b_name
        ));
        output.push_str(&format!("{:-<20} {:-<15} {:-<15}\n", "", "", ""));

        // Cost comparison
        if self.config.show_cost {
            output.push_str(&format!(
                "{:<20} {:>15} {:>15}\n",
                "Total Cost",
                format_cost(summary.total_cost_a),
                format_cost(summary.total_cost_b)
            ));
        }

        // Latency comparison
        if self.config.show_latency {
            output.push_str(&format!(
                "{:<20} {:>15} {:>15}\n",
                "Avg Latency",
                format_duration(summary.avg_latency_a),
                format_duration(summary.avg_latency_b)
            ));
        }

        // Token comparison
        output.push_str(&format!(
            "{:<20} {:>15} {:>15}\n",
            "Total Tokens",
            format!(
                "{}/{}",
                summary.total_tokens_a.0, summary.total_tokens_a.1
            ),
            format!(
                "{}/{}",
                summary.total_tokens_b.0, summary.total_tokens_b.1
            )
        ));

        // Winner indicator
        if summary.total_cost_a < summary.total_cost_b {
            output.push_str(&format!(
                "\n{} is cheaper by {}\n",
                self.styled(&summary.prompt_a_name, Style::Success),
                format_cost(summary.total_cost_b - summary.total_cost_a)
            ));
        } else if summary.total_cost_b < summary.total_cost_a {
            output.push_str(&format!(
                "\n{} is cheaper by {}\n",
                self.styled(&summary.prompt_b_name, Style::Success),
                format_cost(summary.total_cost_a - summary.total_cost_b)
            ));
        }

        output
    }

    /// Write comparison to stdout
    pub fn write_comparison(&self, row: &ComparisonRow) -> io::Result<()> {
        let output = self.format_comparison(row);
        io::stdout().write_all(output.as_bytes())
    }

    /// Write summary to stdout
    pub fn write_summary(&self, summary: &ComparisonSummary) -> io::Result<()> {
        let output = self.format_summary(summary);
        io::stdout().write_all(output.as_bytes())
    }

    fn format_metrics(&self, tokens: (u32, u32), latency: Duration, cost: f64) -> String {
        let mut parts = vec![];
        
        parts.push(format!("{}in/{}out tokens", tokens.0, tokens.1));
        
        if self.config.show_latency {
            parts.push(format_duration(latency));
        }
        
        if self.config.show_cost {
            parts.push(format_cost(cost));
        }
        
        parts.join(" | ")
    }

    fn styled(&self, text: &str, style: Style) -> String {
        if self.config.color {
            match style {
                Style::Header => text.bold().to_string(),
                Style::Success => text.green().to_string(),
                Style::Error => text.red().to_string(),
                Style::Dim => text.dimmed().to_string(),
            }
        } else {
            text.to_string()
        }
    }
}

impl Default for TextFormatter {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
enum Style {
    Header,
    Success,
    Error,
    Dim,
}

/// Format a cost value
pub fn format_cost(cost: f64) -> String {
    if cost < 0.001 {
        format!("${:.6}", cost)
    } else if cost < 0.01 {
        format!("${:.4}", cost)
    } else {
        format!("${:.2}", cost)
    }
}

/// Format a duration
pub fn format_duration(duration: Duration) -> String {
    let ms = duration.as_millis();
    if ms < 1000 {
        format!("{}ms", ms)
    } else {
        format!("{:.1}s", duration.as_secs_f64())
    }
}

/// Wrap text to a maximum width
fn wrap_text(text: &str, max_width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    
    for paragraph in text.lines() {
        if paragraph.is_empty() {
            lines.push(String::new());
            continue;
        }
        
        let mut current_line = String::new();
        
        for word in paragraph.split_whitespace() {
            if current_line.is_empty() {
                if word.len() > max_width {
                    // Word is longer than max width, split it
                    for chunk in word.as_bytes().chunks(max_width) {
                        lines.push(String::from_utf8_lossy(chunk).to_string());
                    }
                } else {
                    current_line = word.to_string();
                }
            } else if current_line.len() + 1 + word.len() <= max_width {
                current_line.push(' ');
                current_line.push_str(word);
            } else {
                lines.push(current_line);
                current_line = word.to_string();
            }
        }
        
        if !current_line.is_empty() {
            lines.push(current_line);
        }
    }
    
    if lines.is_empty() {
        lines.push(String::new());
    }
    
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_cost_small() {
        assert_eq!(format_cost(0.000001), "$0.000001");
        assert_eq!(format_cost(0.0001), "$0.000100");  // 6 decimal places for tiny values
    }

    #[test]
    fn test_format_cost_medium() {
        assert_eq!(format_cost(0.005), "$0.0050");
    }

    #[test]
    fn test_format_cost_large() {
        assert_eq!(format_cost(1.50), "$1.50");
    }

    #[test]
    fn test_format_duration_ms() {
        assert_eq!(format_duration(Duration::from_millis(500)), "500ms");
    }

    #[test]
    fn test_format_duration_seconds() {
        assert_eq!(format_duration(Duration::from_millis(1500)), "1.5s");
    }

    #[test]
    fn test_wrap_text_short() {
        let lines = wrap_text("Hello world", 20);
        assert_eq!(lines, vec!["Hello world"]);
    }

    #[test]
    fn test_wrap_text_long() {
        let lines = wrap_text("This is a longer text that should wrap", 15);
        assert!(lines.len() > 1);
        for line in &lines {
            assert!(line.len() <= 15);
        }
    }

    #[test]
    fn test_wrap_text_preserves_paragraphs() {
        let lines = wrap_text("Line 1\n\nLine 2", 20);
        assert!(lines.contains(&String::new()));
    }

    #[test]
    fn test_formatter_no_color() {
        let config = TextConfig {
            color: false,
            ..Default::default()
        };
        let formatter = TextFormatter::with_config(config);
        let row = ComparisonRow {
            prompt_a: "A".into(),
            prompt_b: "B".into(),
            response_a: "Hello".into(),
            response_b: "Hi".into(),
            tokens_a: (10, 5),
            tokens_b: (8, 4),
            latency_a: Duration::from_millis(100),
            latency_b: Duration::from_millis(90),
            cost_a: 0.001,
            cost_b: 0.0008,
            test_case: None,
            judge_score: None,
        };
        let output = formatter.format_comparison(&row);
        assert!(output.contains("Hello"));
        assert!(output.contains("Hi"));
    }

    #[test]
    fn test_formatter_with_test_case() {
        let formatter = TextFormatter::new();
        let row = ComparisonRow {
            prompt_a: "A".into(),
            prompt_b: "B".into(),
            response_a: "Response".into(),
            response_b: "Response".into(),
            tokens_a: (10, 5),
            tokens_b: (10, 5),
            latency_a: Duration::from_millis(100),
            latency_b: Duration::from_millis(100),
            cost_a: 0.001,
            cost_b: 0.001,
            test_case: Some("Test 1".into()),
            judge_score: None,
        };
        let output = formatter.format_comparison(&row);
        assert!(output.contains("Test Case: Test 1"));
    }

    #[test]
    fn test_formatter_with_judge_score() {
        let config = TextConfig {
            color: false,
            ..Default::default()
        };
        let formatter = TextFormatter::with_config(config);
        let row = ComparisonRow {
            prompt_a: "A".into(),
            prompt_b: "B".into(),
            response_a: "Response A".into(),
            response_b: "Response B".into(),
            tokens_a: (10, 5),
            tokens_b: (10, 5),
            latency_a: Duration::from_millis(100),
            latency_b: Duration::from_millis(100),
            cost_a: 0.001,
            cost_b: 0.001,
            test_case: None,
            judge_score: Some(JudgeScore {
                score: 8,
                explanation: "A is more detailed".into(),
                winner: Winner::A,
            }),
        };
        let output = formatter.format_comparison(&row);
        assert!(output.contains("Winner: A"));
        assert!(output.contains("score: 8"));
        assert!(output.contains("A is more detailed"));
    }

    #[test]
    fn test_summary_format() {
        let config = TextConfig {
            color: false,
            ..Default::default()
        };
        let formatter = TextFormatter::with_config(config);
        let summary = ComparisonSummary {
            total_runs: 5,
            prompt_a_name: "Prompt A".into(),
            prompt_b_name: "Prompt B".into(),
            total_cost_a: 0.01,
            total_cost_b: 0.02,
            avg_latency_a: Duration::from_millis(100),
            avg_latency_b: Duration::from_millis(150),
            total_tokens_a: (100, 50),
            total_tokens_b: (120, 60),
        };
        let output = formatter.format_summary(&summary);
        assert!(output.contains("Summary"));
        assert!(output.contains("Total runs: 5"));
        assert!(output.contains("Prompt A"));
        assert!(output.contains("cheaper"));
    }

    #[test]
    fn test_default_config() {
        let config = TextConfig::default();
        assert!(config.color);
        assert_eq!(config.max_width, 60);
        assert!(config.show_cost);
        assert!(config.show_latency);
    }
}
