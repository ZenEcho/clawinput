use async_trait::async_trait;

use super::AiProvider;
use crate::ai::types::{AiRequest, AiResult};

pub struct MockProvider;

#[async_trait]
impl AiProvider for MockProvider {
    async fn process(&self, req: AiRequest) -> Result<Vec<AiResult>, String> {
        let trimmed = req.input.trim();

        if trimmed.is_empty() {
            return Ok(vec![]);
        }

        let action_id = req.context.as_deref().unwrap_or_default();
        let results = match action_id {
            "continue" => vec![
                AiResult {
                    text: continue_writing(trimmed),
                    label: Some(String::from("Natural continuation")),
                },
                AiResult {
                    text: continue_with_next_step(trimmed),
                    label: Some(String::from("Next-step continuation")),
                },
            ],
            "shorter" => vec![AiResult {
                text: shorten(trimmed),
                label: Some(String::from("Shorter version")),
            }],
            "professional" => vec![AiResult {
                text: to_professional(trimmed),
                label: Some(String::from("Professional rewrite")),
            }],
            "reply" => vec![
                AiResult {
                    text: suggest_reply(trimmed),
                    label: Some(String::from("Friendly reply")),
                },
                AiResult {
                    text: suggest_concise_reply(trimmed),
                    label: Some(String::from("Concise reply")),
                },
            ],
            "rewrite_formal" => vec![AiResult {
                text: to_formal(trimmed),
                label: Some(String::from("Formal rewrite")),
            }],
            "rewrite_casual" => vec![AiResult {
                text: to_casual(trimmed),
                label: Some(String::from("Casual rewrite")),
            }],
            "summarize" => vec![AiResult {
                text: summarize(trimmed),
                label: Some(String::from("Short summary")),
            }],
            "translate_en" => vec![AiResult {
                text: translate_to_english(trimmed),
                label: Some(String::from("English translation")),
            }],
            "rewrite" => vec![
                AiResult {
                    text: to_formal(trimmed),
                    label: Some(String::from("Formal rewrite")),
                },
                AiResult {
                    text: to_casual(trimmed),
                    label: Some(String::from("Casual rewrite")),
                },
            ],
            "expand" => vec![AiResult {
                text: format!(
                    "{}\n\nAdditional detail: This expands the original text with more context, a clearer transition, and a stronger finish.",
                    trimmed
                ),
                label: Some(String::from("Extended version")),
            }],
            _ => vec![AiResult {
                text: trimmed.to_string(),
                label: None,
            }],
        };

        Ok(results)
    }
}

fn to_formal(input: &str) -> String {
    format!(
        "Please consider the following refined version of the text: {}",
        input
    )
}

fn to_professional(input: &str) -> String {
    format!(
        "Thank you for the update. Here is a more polished version:\n\n{}",
        input
    )
}

fn to_casual(input: &str) -> String {
    format!("Here is a more relaxed version: {}", input)
}

fn continue_writing(input: &str) -> String {
    format!(
        "{} Furthermore, this keeps the same tone while adding a clear follow-through and a natural closing thought.",
        input
    )
}

fn continue_with_next_step(input: &str) -> String {
    format!(
        "{} The next step is to confirm the plan, align on timing, and move forward with confidence.",
        input
    )
}

fn shorten(input: &str) -> String {
    let summary = summarize(input);
    if summary == input {
        format!("Shorter version: {}", input)
    } else {
        summary
    }
}

fn summarize(input: &str) -> String {
    let max_chars = 120;
    if input.chars().count() <= max_chars {
        return input.to_string();
    }

    let summary: String = input.chars().take(max_chars).collect();
    format!("{}...", summary.trim_end())
}

fn translate_to_english(input: &str) -> String {
    format!("Translated to English (mock): {}", input)
}

fn suggest_reply(input: &str) -> String {
    format!(
        "Thanks for the message. {} I can take care of it and will follow up shortly.",
        summarize(input)
    )
}

fn suggest_concise_reply(input: &str) -> String {
    format!("Sounds good. {} I'll reply with an update soon.", summarize(input))
}
