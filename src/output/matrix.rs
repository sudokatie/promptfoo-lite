//! Matrix output formatter for test case results
//!
//! Displays results as a grid: test cases as rows, prompts as columns.

use std::io::{self, Write};

use colored::Colorize;

/// Configuration for matrix output
#[derive(Debug, Clone)]
pub struct MatrixConfig {
    /// Enable colors in output
    pub color: bool,
    /// Maximum width for each cell
    pub cell_width: usize,
    /// Show scores if available
    pub show_scores: bool,
}

impl Default for MatrixConfig {
    fn default() -> Self {
        Self {
            color: true,
            cell_width: 30,
            show_scores: true,
        }
    }
}

/// A single cell in the results matrix
#[derive(Debug, Clone)]
pub struct MatrixCell {
    /// Truncated response preview
    pub preview: String,
    /// Optional score (0.0-1.0)
    pub score: Option<f64>,
    /// Whether this was the winner (in comparison mode)
    pub winner: bool,
}

/// A row in the matrix (one test case)
#[derive(Debug, Clone)]
pub struct MatrixRow {
    /// Test case description or variables summary
    pub label: String,
    /// Results for each prompt (one per column)
    pub cells: Vec<MatrixCell>,
}

/// The full results matrix
#[derive(Debug, Clone)]
pub struct ResultsMatrix {
    /// Column headers (prompt names/files)
    pub columns: Vec<String>,
    /// Rows (one per test case)
    pub rows: Vec<MatrixRow>,
}

impl ResultsMatrix {
    /// Create a new empty matrix with given column headers
    pub fn new(columns: Vec<String>) -> Self {
        Self {
            columns,
            rows: Vec::new(),
        }
    }

    /// Add a row to the matrix
    pub fn add_row(&mut self, row: MatrixRow) {
        self.rows.push(row);
    }

    /// Generate summary statistics
    pub fn summary(&self) -> MatrixSummary {
        let mut winner_counts = vec![0usize; self.columns.len()];
        let mut total_scores = vec![0.0f64; self.columns.len()];
        let mut score_counts = vec![0usize; self.columns.len()];

        for row in &self.rows {
            for (i, cell) in row.cells.iter().enumerate() {
                if cell.winner {
                    winner_counts[i] += 1;
                }
                if let Some(score) = cell.score {
                    total_scores[i] += score;
                    score_counts[i] += 1;
                }
            }
        }

        let avg_scores: Vec<Option<f64>> = total_scores
            .iter()
            .zip(score_counts.iter())
            .map(|(&total, &count)| {
                if count > 0 {
                    Some(total / count as f64)
                } else {
                    None
                }
            })
            .collect();

        MatrixSummary {
            winner_counts,
            avg_scores,
            total_rows: self.rows.len(),
        }
    }
}

/// Summary statistics for the matrix
#[derive(Debug, Clone)]
pub struct MatrixSummary {
    /// Number of wins per column
    pub winner_counts: Vec<usize>,
    /// Average score per column (if scores available)
    pub avg_scores: Vec<Option<f64>>,
    /// Total number of test cases
    pub total_rows: usize,
}

/// Format and write the matrix to output
pub fn write_matrix<W: Write>(
    writer: &mut W,
    matrix: &ResultsMatrix,
    config: &MatrixConfig,
) -> io::Result<()> {
    if matrix.rows.is_empty() {
        writeln!(writer, "No results to display.")?;
        return Ok(());
    }

    // Calculate column widths
    let label_width = matrix
        .rows
        .iter()
        .map(|r| r.label.len())
        .max()
        .unwrap_or(10)
        .max(10)
        .min(20);

    let cell_width = config.cell_width;

    // Print header
    write!(writer, "{:width$}", "Test Case", width = label_width)?;
    for col in &matrix.columns {
        let truncated = truncate_str(col, cell_width);
        write!(writer, " | {:^width$}", truncated, width = cell_width)?;
    }
    writeln!(writer)?;

    // Print separator
    write!(writer, "{}", "-".repeat(label_width))?;
    for _ in &matrix.columns {
        write!(writer, "-+-{}", "-".repeat(cell_width))?;
    }
    writeln!(writer)?;

    // Print rows
    for row in &matrix.rows {
        let label = truncate_str(&row.label, label_width);
        write!(writer, "{:width$}", label, width = label_width)?;

        for cell in &row.cells {
            let preview = truncate_str(&cell.preview, cell_width - 6);
            let content = if let Some(score) = cell.score {
                format!("{} [{:.0}%]", preview, score * 100.0)
            } else {
                preview.to_string()
            };

            let content = truncate_str(&content, cell_width);
            let formatted = if config.color && cell.winner {
                format!("{:^width$}", content.green().bold(), width = cell_width)
            } else {
                format!("{:^width$}", content, width = cell_width)
            };
            write!(writer, " | {}", formatted)?;
        }
        writeln!(writer)?;
    }

    // Print summary
    let summary = matrix.summary();
    writeln!(writer)?;
    write!(writer, "{:width$}", "Wins", width = label_width)?;
    for (i, count) in summary.winner_counts.iter().enumerate() {
        let pct = if summary.total_rows > 0 {
            *count as f64 / summary.total_rows as f64 * 100.0
        } else {
            0.0
        };
        let text = format!("{} ({:.0}%)", count, pct);
        write!(writer, " | {:^width$}", text, width = cell_width)?;

        // Suppress unused variable warning
        let _ = i;
    }
    writeln!(writer)?;

    if summary.avg_scores.iter().any(|s| s.is_some()) {
        write!(writer, "{:width$}", "Avg Score", width = label_width)?;
        for score in &summary.avg_scores {
            let text = match score {
                Some(s) => format!("{:.1}%", s * 100.0),
                None => "-".to_string(),
            };
            write!(writer, " | {:^width$}", text, width = cell_width)?;
        }
        writeln!(writer)?;
    }

    Ok(())
}

/// Truncate a string to fit within max_width, adding ellipsis if needed
fn truncate_str(s: &str, max_width: usize) -> String {
    let s = s.replace('\n', " ").replace('\r', "");
    if s.len() <= max_width {
        s
    } else if max_width <= 3 {
        ".".repeat(max_width)
    } else {
        format!("{}...", &s[..max_width - 3])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_truncate_str_short() {
        assert_eq!(truncate_str("hello", 10), "hello");
    }

    #[test]
    fn test_truncate_str_exact() {
        assert_eq!(truncate_str("hello", 5), "hello");
    }

    #[test]
    fn test_truncate_str_long() {
        assert_eq!(truncate_str("hello world", 8), "hello...");
    }

    #[test]
    fn test_truncate_str_newlines() {
        assert_eq!(truncate_str("hello\nworld", 20), "hello world");
    }

    #[test]
    fn test_matrix_summary() {
        let mut matrix = ResultsMatrix::new(vec!["A".into(), "B".into()]);
        matrix.add_row(MatrixRow {
            label: "test1".into(),
            cells: vec![
                MatrixCell {
                    preview: "result".into(),
                    score: Some(0.8),
                    winner: true,
                },
                MatrixCell {
                    preview: "result".into(),
                    score: Some(0.6),
                    winner: false,
                },
            ],
        });
        matrix.add_row(MatrixRow {
            label: "test2".into(),
            cells: vec![
                MatrixCell {
                    preview: "result".into(),
                    score: Some(0.7),
                    winner: false,
                },
                MatrixCell {
                    preview: "result".into(),
                    score: Some(0.9),
                    winner: true,
                },
            ],
        });

        let summary = matrix.summary();
        assert_eq!(summary.total_rows, 2);
        assert_eq!(summary.winner_counts, vec![1, 1]);
        assert_eq!(summary.avg_scores[0], Some(0.75));
        assert_eq!(summary.avg_scores[1], Some(0.75));
    }

    #[test]
    fn test_write_matrix_empty() {
        let matrix = ResultsMatrix::new(vec!["A".into()]);
        let mut output = Vec::new();
        write_matrix(&mut output, &matrix, &MatrixConfig::default()).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("No results"));
    }

    #[test]
    fn test_write_matrix_basic() {
        let mut matrix = ResultsMatrix::new(vec!["Prompt A".into(), "Prompt B".into()]);
        matrix.add_row(MatrixRow {
            label: "case1".into(),
            cells: vec![
                MatrixCell {
                    preview: "Hello".into(),
                    score: None,
                    winner: true,
                },
                MatrixCell {
                    preview: "Hi".into(),
                    score: None,
                    winner: false,
                },
            ],
        });

        let mut output = Vec::new();
        let config = MatrixConfig {
            color: false,
            ..Default::default()
        };
        write_matrix(&mut output, &matrix, &config).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("Test Case"));
        assert!(output.contains("Prompt A"));
        assert!(output.contains("Hello"));
    }
}
