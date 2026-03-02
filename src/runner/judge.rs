//! LLM-as-judge scoring for prompt comparison

use crate::error::{Error, Result};
use crate::provider::Provider;
use crate::types::RequestConfig;

/// Score from the judge
#[derive(Debug, Clone)]
pub struct JudgeScore {
    /// Overall score (1-10)
    pub score: u8,
    /// Explanation for the score
    pub explanation: String,
    /// Which response won (A, B, or Tie)
    pub winner: Winner,
}

/// Winner of a comparison
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Winner {
    A,
    B,
    Tie,
}

impl std::fmt::Display for Winner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Winner::A => write!(f, "A"),
            Winner::B => write!(f, "B"),
            Winner::Tie => write!(f, "Tie"),
        }
    }
}

/// Default rubric for judging
pub const DEFAULT_RUBRIC: &str = r#"You are an expert judge evaluating AI responses.

Compare the two responses below and determine which is better.

Criteria:
- Accuracy: Is the information correct?
- Completeness: Does it fully address the prompt?
- Clarity: Is it well-written and easy to understand?
- Relevance: Does it stay on topic?

Response A:
{{response_a}}

Response B:
{{response_b}}

Respond in JSON format:
{
  "winner": "A" or "B" or "Tie",
  "score_a": 1-10,
  "score_b": 1-10,
  "explanation": "Brief explanation of your decision"
}"#;

/// Judge for comparing responses
pub struct Judge {
    rubric: String,
}

impl Judge {
    /// Create a new judge with default rubric
    pub fn new() -> Self {
        Self {
            rubric: DEFAULT_RUBRIC.to_string(),
        }
    }

    /// Create with custom rubric
    pub fn with_rubric(rubric: String) -> Self {
        Self { rubric }
    }

    /// Judge two responses
    pub async fn judge(
        &self,
        provider: &dyn Provider,
        model: &str,
        response_a: &str,
        response_b: &str,
    ) -> Result<JudgeScore> {
        // Build the prompt
        let prompt = self
            .rubric
            .replace("{{response_a}}", response_a)
            .replace("{{response_b}}", response_b);

        // Call the judge model
        let config = RequestConfig {
            temperature: 0.0, // Deterministic for judging
            max_tokens: 500,
            stream: false,
            ..Default::default()
        };

        let response = provider.complete(&prompt, &config).await?;

        // Parse the response
        parse_judge_response(&response.content)
    }
}

impl Default for Judge {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse the judge's JSON response
fn parse_judge_response(content: &str) -> Result<JudgeScore> {
    // Try to extract JSON from the response (may be wrapped in markdown)
    let json_str = extract_json(content);

    let parsed: serde_json::Value = serde_json::from_str(json_str).map_err(|e| Error::Input {
        message: format!(
            "Failed to parse judge response as JSON: {}. Response: {}",
            e, content
        ),
        path: None,
        line: None,
    })?;

    let winner = match parsed.get("winner").and_then(|v| v.as_str()) {
        Some("A") | Some("a") => Winner::A,
        Some("B") | Some("b") => Winner::B,
        Some("Tie") | Some("tie") | Some("TIE") => Winner::Tie,
        _ => {
            // Try to infer from scores
            let score_a = parsed.get("score_a").and_then(|v| v.as_u64()).unwrap_or(5) as u8;
            let score_b = parsed.get("score_b").and_then(|v| v.as_u64()).unwrap_or(5) as u8;
            if score_a > score_b {
                Winner::A
            } else if score_b > score_a {
                Winner::B
            } else {
                Winner::Tie
            }
        }
    };

    let score_a = parsed.get("score_a").and_then(|v| v.as_u64()).unwrap_or(5) as u8;
    let score_b = parsed.get("score_b").and_then(|v| v.as_u64()).unwrap_or(5) as u8;

    let explanation = parsed
        .get("explanation")
        .and_then(|v| v.as_str())
        .unwrap_or("No explanation provided")
        .to_string();

    // Use the winning score as the overall score
    let score = match winner {
        Winner::A => score_a,
        Winner::B => score_b,
        Winner::Tie => (score_a + score_b) / 2,
    };

    Ok(JudgeScore {
        score,
        explanation,
        winner,
    })
}

/// Extract JSON from a potentially markdown-wrapped response
fn extract_json(content: &str) -> &str {
    let content = content.trim();

    // Check for markdown code block
    if content.starts_with("```") {
        if let Some(start) = content.find('{') {
            if let Some(end) = content.rfind('}') {
                return &content[start..=end];
            }
        }
    }

    // Check if it starts with {
    if content.starts_with('{') {
        return content;
    }

    // Try to find JSON object
    if let Some(start) = content.find('{') {
        if let Some(end) = content.rfind('}') {
            return &content[start..=end];
        }
    }

    content
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_winner_display() {
        assert_eq!(format!("{}", Winner::A), "A");
        assert_eq!(format!("{}", Winner::B), "B");
        assert_eq!(format!("{}", Winner::Tie), "Tie");
    }

    #[test]
    fn test_parse_judge_response_valid() {
        let json =
            r#"{"winner": "A", "score_a": 8, "score_b": 6, "explanation": "Response A is better"}"#;
        let result = parse_judge_response(json).unwrap();
        assert_eq!(result.winner, Winner::A);
        assert_eq!(result.score, 8);
        assert_eq!(result.explanation, "Response A is better");
    }

    #[test]
    fn test_parse_judge_response_lowercase_winner() {
        let json = r#"{"winner": "b", "score_a": 5, "score_b": 9, "explanation": "B wins"}"#;
        let result = parse_judge_response(json).unwrap();
        assert_eq!(result.winner, Winner::B);
        assert_eq!(result.score, 9);
    }

    #[test]
    fn test_parse_judge_response_tie() {
        let json =
            r#"{"winner": "Tie", "score_a": 7, "score_b": 7, "explanation": "Equal quality"}"#;
        let result = parse_judge_response(json).unwrap();
        assert_eq!(result.winner, Winner::Tie);
        assert_eq!(result.score, 7);
    }

    #[test]
    fn test_parse_judge_response_infer_winner() {
        let json = r#"{"score_a": 9, "score_b": 4, "explanation": "A is much better"}"#;
        let result = parse_judge_response(json).unwrap();
        assert_eq!(result.winner, Winner::A);
    }

    #[test]
    fn test_parse_judge_response_missing_scores() {
        let json = r#"{"winner": "A", "explanation": "Just better"}"#;
        let result = parse_judge_response(json).unwrap();
        assert_eq!(result.winner, Winner::A);
        assert_eq!(result.score, 5); // Default
    }

    #[test]
    fn test_extract_json_plain() {
        let json = r#"{"winner": "A"}"#;
        assert_eq!(extract_json(json), json);
    }

    #[test]
    fn test_extract_json_markdown() {
        let content = "```json\n{\"winner\": \"A\"}\n```";
        assert_eq!(extract_json(content), r#"{"winner": "A"}"#);
    }

    #[test]
    fn test_extract_json_with_preamble() {
        let content = "Here is my assessment:\n{\"winner\": \"B\", \"score_a\": 5, \"score_b\": 8}";
        let extracted = extract_json(content);
        assert!(extracted.starts_with('{'));
        assert!(extracted.ends_with('}'));
    }

    #[test]
    fn test_judge_default() {
        let judge = Judge::default();
        assert!(judge.rubric.contains("Accuracy"));
    }

    #[test]
    fn test_judge_custom_rubric() {
        let judge = Judge::with_rubric("Custom {{response_a}} vs {{response_b}}".to_string());
        assert!(judge.rubric.contains("Custom"));
    }

    #[test]
    fn test_parse_invalid_json() {
        let result = parse_judge_response("not json at all");
        assert!(result.is_err());
    }
}
