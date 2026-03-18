use std::time::Duration;

use async_trait::async_trait;
use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};

use super::AiProvider;
use crate::ai::types::{AiRequest, AiResult};

pub struct OpenAiProvider {
    client: reqwest::Client,
    api_key: String,
    base_url: String,
    model: String,
    candidate_count: usize,
}

impl OpenAiProvider {
    pub fn new(
        base_url: String,
        api_key: String,
        model: String,
        timeout_ms: u64,
        candidate_count: usize,
    ) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(timeout_ms.max(1_000)))
            .build()
            .map_err(|error| format!("Unable to initialize the OpenAI client: {error}"))?;
        let api_key = api_key.trim().to_string();
        if api_key.is_empty() {
            return Err(String::from("API key is required."));
        }

        let model = model.trim().to_string();
        if model.is_empty() {
            return Err(String::from("Model is required."));
        }

        Ok(Self {
            client,
            api_key,
            base_url: normalize_endpoint(&base_url)?,
            model,
            candidate_count: candidate_count.max(1),
        })
    }
}

#[async_trait]
impl AiProvider for OpenAiProvider {
    async fn process(&self, req: AiRequest) -> Result<Vec<AiResult>, String> {
        let request = ChatCompletionRequest {
            model: self.model.clone(),
            n: self.candidate_count,
            messages: vec![
                ChatMessage {
                    role: String::from("system"),
                    content: req.action,
                },
                ChatMessage {
                    role: String::from("user"),
                    content: req.input,
                },
            ],
        };

        let response = self
            .client
            .post(&self.base_url)
            .bearer_auth(&self.api_key)
            .json(&request)
            .send()
            .await
            .map_err(|error| format!("Remote model request failed: {error}"))?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format_error_response(status, &body));
        }

        let payload: ChatCompletionResponse = response
            .json()
            .await
            .map_err(|error| format!("Unable to parse the OpenAI response: {error}"))?;

        let results: Vec<AiResult> = payload
            .choices
            .into_iter()
            .enumerate()
            .filter_map(|(index, choice)| {
                let text = choice.message.content.trim().to_string();
                if text.is_empty() {
                    return None;
                }

                Some(AiResult {
                    text,
                    label: Some(format!("Candidate {}", index + 1)),
                })
            })
            .collect();

        Ok(results)
    }
}

fn format_error_response(status: StatusCode, body: &str) -> String {
    if let Ok(error) = serde_json::from_str::<OpenAiErrorEnvelope>(body) {
        return format!(
            "Remote model request failed ({}): {}",
            status.as_u16(),
            error.error.message
        );
    }

    let trimmed = body.trim();
    if trimmed.is_empty() {
        format!("Remote model request failed with status {}.", status.as_u16())
    } else {
        format!("Remote model request failed ({}): {}", status.as_u16(), trimmed)
    }
}

fn normalize_endpoint(value: &str) -> Result<String, String> {
    let mut url = Url::parse(value.trim())
        .map_err(|_| String::from("Base URL must be a valid absolute URL."))?;
    let mut segments: Vec<String> = url
        .path_segments()
        .map(|parts| {
            parts
                .filter(|part| !part.is_empty())
                .map(String::from)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    if segments.ends_with(&[String::from("chat"), String::from("completions")]) {
        segments.truncate(segments.len().saturating_sub(2));
    }

    let new_path = if segments.is_empty() {
        String::from("/chat/completions")
    } else {
        format!("/{}/chat/completions", segments.join("/"))
    };
    url.set_path(&new_path);
    url.set_query(None);
    url.set_fragment(None);

    Ok(url.to_string())
}

#[derive(Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ChatMessage>,
    n: usize,
}

#[derive(Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatMessageResponse,
}

#[derive(Deserialize)]
struct ChatMessageResponse {
    content: String,
}

#[derive(Deserialize)]
struct OpenAiErrorEnvelope {
    error: OpenAiError,
}

#[derive(Deserialize)]
struct OpenAiError {
    message: String,
}
