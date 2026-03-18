use std::time::{Duration, Instant};

use reqwest::{StatusCode, Url};
use serde::{Deserialize, Serialize};

use crate::model_config::{ModelConfigInput, ModelProviderType, PreparedModelConfigInput};

#[derive(Clone, Serialize)]
pub struct ModelTestResult {
    pub success: bool,
    pub message: String,
    pub latency_ms: Option<u64>,
    pub detected_models_count: Option<usize>,
}

#[derive(Clone, Serialize)]
pub struct ModelListResponse {
    pub models: Vec<RemoteModelInfo>,
}

#[derive(Clone, Serialize)]
pub struct RemoteModelInfo {
    pub id: String,
    pub owned_by: Option<String>,
    pub object: Option<String>,
}

pub async fn test_model_config(input: &ModelConfigInput, timeout_ms: u64) -> ModelTestResult {
    let prepared = match PreparedModelConfigInput::validate_for_connection(input) {
        Ok(prepared) => prepared,
        Err(error) => {
            return ModelTestResult {
                success: false,
                message: error,
                latency_ms: None,
                detected_models_count: None,
            }
        }
    };

    let client = match build_client(timeout_ms) {
        Ok(client) => client,
        Err(error) => {
            return ModelTestResult {
                success: false,
                message: error,
                latency_ms: None,
                detected_models_count: None,
            }
        }
    };

    let started = Instant::now();

    match fetch_models_internal(&client, &prepared).await {
        Ok(models) => ModelTestResult {
            success: true,
            message: if models.is_empty() {
                String::from("Connection succeeded, but the server did not return any models.")
            } else {
                format!("Connection succeeded. Found {} available model(s).", models.len())
            },
            latency_ms: Some(started.elapsed().as_millis() as u64),
            detected_models_count: Some(models.len()),
        },
        Err(models_error) => {
            if prepared.model.trim().is_empty() {
                return ModelTestResult {
                    success: false,
                    message: models_error.user_message(&prepared.api_key),
                    latency_ms: Some(started.elapsed().as_millis() as u64),
                    detected_models_count: None,
                };
            }

            match send_test_completion(&client, &prepared).await {
                Ok(()) => ModelTestResult {
                    success: true,
                    message: String::from(
                        "Connection succeeded with a minimal completion request.",
                    ),
                    latency_ms: Some(started.elapsed().as_millis() as u64),
                    detected_models_count: None,
                },
                Err(chat_error) => ModelTestResult {
                    success: false,
                    message: chat_error.user_message(&prepared.api_key),
                    latency_ms: Some(started.elapsed().as_millis() as u64),
                    detected_models_count: None,
                },
            }
        }
    }
}

pub async fn fetch_models_for_config(
    input: &ModelConfigInput,
    timeout_ms: u64,
) -> Result<ModelListResponse, String> {
    let prepared = PreparedModelConfigInput::validate_for_connection(input)?;
    let client = build_client(timeout_ms)?;
    let mut models = fetch_models_internal(&client, &prepared)
        .await
        .map_err(|error| error.user_message(&prepared.api_key))?;

    models.sort_by(|left, right| left.id.to_ascii_lowercase().cmp(&right.id.to_ascii_lowercase()));

    Ok(ModelListResponse { models })
}

fn build_client(timeout_ms: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_millis(timeout_ms.max(1_000)))
        .build()
        .map_err(|error| format!("Unable to initialize the remote model client: {error}"))
}

async fn fetch_models_internal(
    client: &reqwest::Client,
    prepared: &PreparedModelConfigInput,
) -> Result<Vec<RemoteModelInfo>, RemoteRequestError> {
    match prepared.provider_type {
        ModelProviderType::OpenAiCompatible => {
            let endpoint = append_path(&prepared.base_url, &["models"])
                .map_err(RemoteRequestError::message)?;
            let response = client
                .get(endpoint)
                .bearer_auth(&prepared.api_key)
                .send()
                .await
                .map_err(RemoteRequestError::request)?;
            parse_response(response, parse_models_payload, "Model list").await
        }
    }
}

async fn send_test_completion(
    client: &reqwest::Client,
    prepared: &PreparedModelConfigInput,
) -> Result<(), RemoteRequestError> {
    match prepared.provider_type {
        ModelProviderType::OpenAiCompatible => {
            let endpoint = append_path(&prepared.base_url, &["chat", "completions"])
                .map_err(RemoteRequestError::message)?;
            let response = client
                .post(endpoint)
                .bearer_auth(&prepared.api_key)
                .json(&ChatCompletionRequest {
                    model: prepared.model.clone(),
                    messages: vec![ChatMessage {
                        role: String::from("user"),
                        content: String::from("ping"),
                    }],
                    max_tokens: 4,
                    n: 1,
                })
                .send()
                .await
                .map_err(RemoteRequestError::request)?;

            parse_response(response, |_| Ok(()), "Connection test").await
        }
    }
}

async fn parse_response<T, F>(
    response: reqwest::Response,
    parse_success: F,
    request_label: &str,
) -> Result<T, RemoteRequestError>
where
    F: FnOnce(String) -> Result<T, RemoteRequestError>,
{
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| RemoteRequestError::message(format!(
            "{request_label} response could not be read: {error}"
        )))?;

    if !status.is_success() {
        return Err(RemoteRequestError::status(
            status,
            sanitize_server_message(status, &body, request_label),
        ));
    }

    parse_success(body)
}

fn parse_models_payload(body: String) -> Result<Vec<RemoteModelInfo>, RemoteRequestError> {
    let payload: ModelListEnvelope = serde_json::from_str(&body).map_err(|error| {
        RemoteRequestError::message(format!(
            "Model list response could not be parsed: {error}"
        ))
    })?;

    Ok(payload
        .data
        .into_iter()
        .filter_map(|entry| {
            let id = entry.id.trim().to_string();
            if id.is_empty() {
                return None;
            }

            Some(RemoteModelInfo {
                id,
                owned_by: entry
                    .owned_by
                    .map(|value| value.trim().to_string())
                    .filter(|value| !value.is_empty()),
                object: entry
                    .object
                    .map(|value| value.trim().to_string())
                    .filter(|value| !value.is_empty()),
            })
        })
        .collect())
}

fn append_path(base_url: &str, suffix: &[&str]) -> Result<Url, String> {
    let mut url = Url::parse(base_url).map_err(|_| String::from("Base URL must be valid."))?;
    let mut segments = url
        .path_segments_mut()
        .map_err(|_| String::from("Base URL cannot be used for this request."))?;

    for part in suffix {
        segments.push(part);
    }
    drop(segments);

    Ok(url)
}

fn sanitize_server_message(status: StatusCode, body: &str, request_label: &str) -> String {
    if let Ok(error) = serde_json::from_str::<RemoteErrorEnvelope>(body) {
        return format!(
            "{request_label} failed ({}): {}",
            status.as_u16(),
            truncate_message(&error.error.message)
        );
    }

    let trimmed = body.trim();
    if trimmed.is_empty() {
        format!("{request_label} failed with status {}.", status.as_u16())
    } else {
        format!(
            "{request_label} failed ({}): {}",
            status.as_u16(),
            truncate_message(trimmed)
        )
    }
}

fn truncate_message(message: &str) -> String {
    const MAX_LEN: usize = 240;

    let mut truncated = String::new();
    for (index, ch) in message.chars().enumerate() {
        if index >= MAX_LEN {
            truncated.push_str("...");
            return truncated;
        }

        truncated.push(ch);
    }

    truncated
}

enum RemoteRequestErrorKind {
    Message(String),
    Status(String),
    Request(String),
}

struct RemoteRequestError {
    kind: RemoteRequestErrorKind,
}

impl RemoteRequestError {
    fn message(message: String) -> Self {
        Self {
            kind: RemoteRequestErrorKind::Message(message),
        }
    }

    fn status(status: StatusCode, message: String) -> Self {
        let _ = status;
        Self {
            kind: RemoteRequestErrorKind::Status(message),
        }
    }

    fn request(error: reqwest::Error) -> Self {
        Self {
            kind: RemoteRequestErrorKind::Request(format!("Remote request failed: {error}")),
        }
    }

    fn user_message(&self, api_key: &str) -> String {
        let message = match &self.kind {
            RemoteRequestErrorKind::Message(message)
            | RemoteRequestErrorKind::Request(message) => message.clone(),
            RemoteRequestErrorKind::Status(message) => message.clone(),
        };

        redact_secret(&message, api_key)
    }
}

fn redact_secret(message: &str, api_key: &str) -> String {
    if api_key.is_empty() {
        return message.to_string();
    }

    message.replace(api_key, "[redacted]")
}

#[derive(Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ChatMessage>,
    max_tokens: u16,
    n: u8,
}

#[derive(Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct ModelListEnvelope {
    data: Vec<ModelListItem>,
}

#[derive(Deserialize)]
struct ModelListItem {
    id: String,
    owned_by: Option<String>,
    object: Option<String>,
}

#[derive(Deserialize)]
struct RemoteErrorEnvelope {
    error: RemoteErrorMessage,
}

#[derive(Deserialize)]
struct RemoteErrorMessage {
    message: String,
}

#[cfg(test)]
mod tests {
    use super::{append_path, truncate_message};

    #[test]
    fn append_path_adds_expected_suffix() {
        let url = append_path("https://example.com/v1", &["models"]).expect("url should build");

        assert_eq!(url.as_str(), "https://example.com/v1/models");
    }

    #[test]
    fn truncate_message_caps_output() {
        let input = "a".repeat(260);
        let output = truncate_message(&input);

        assert!(output.len() <= 243);
        assert!(output.ends_with("..."));
    }
}
