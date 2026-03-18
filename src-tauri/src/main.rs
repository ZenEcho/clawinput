#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod app_context;
mod clipboard;
mod hotkey;
mod model_config;
mod persistence;
mod remote_models;

use std::{sync::Mutex, time::Duration};

use serde::Serialize;
use tauri::{Emitter, Manager, PhysicalPosition, Position, WindowEvent};

const MAIN_WINDOW_LABEL: &str = "main";
const SUGGESTION_WINDOW_LABEL: &str = "suggestion";
const COPY_CLIPBOARD_RESTORE_DELAY: Duration = Duration::from_secs(15);
const PASTE_CLIPBOARD_RESTORE_DELAY: Duration = Duration::from_millis(220);

struct AppState {
    assistant: ai::AssistantRuntime,
    app_context: app_context::AppContextRuntime,
    settings: persistence::AppSettings,
    persistence: persistence::AppPersistence,
    model_config_store: Mutex<model_config::ModelConfigStoreFile>,
    history: Mutex<Vec<persistence::HistoryEntry>>,
    last_target_window: Mutex<Option<isize>>,
    last_action: Mutex<String>,
    last_suggestion_action: Mutex<String>,
    last_input: Mutex<String>,
    last_app_info: Mutex<Option<app_context::ForegroundAppInfo>>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct AssistantOpenedPayload {
    input: String,
    last_action: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct AppBootstrapPayload {
    settings: persistence::AppSettings,
    history: Vec<persistence::HistoryEntry>,
    last_action: String,
    last_suggestion_action: String,
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum CaptureSource {
    Selection,
    Clipboard,
    LastInput,
    History,
    Provided,
    Empty,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SuggestionOpenedPayload {
    source_text: String,
    last_action: String,
    capture_source: CaptureSource,
    app_info: Option<app_context::ForegroundAppInfo>,
    auto_triggered: bool,
}

struct ClipboardRestoreRequest {
    snapshot: clipboard::ClipboardSnapshot,
    expected_sequence: u32,
}

struct PreparedInput {
    text: String,
    source: CaptureSource,
    app_info: Option<app_context::ForegroundAppInfo>,
}

#[tauri::command]
fn get_app_bootstrap(app_state: tauri::State<'_, AppState>) -> Result<AppBootstrapPayload, String> {
    let history = app_state
        .history
        .lock()
        .map_err(|_| String::from("Unable to access history"))?
        .clone();

    let last_action = app_state
        .last_action
        .lock()
        .map(|action| action.clone())
        .unwrap_or_else(|_| app_state.assistant.default_action_id());
    let last_suggestion_action = app_state
        .last_suggestion_action
        .lock()
        .map(|action| action.clone())
        .unwrap_or_else(|_| app_state.assistant.default_suggestion_action_id());

    Ok(AppBootstrapPayload {
        settings: app_state.settings.clone(),
        history,
        last_action,
        last_suggestion_action,
    })
}

#[tauri::command]
fn get_model_configs(
    app_state: tauri::State<'_, AppState>,
) -> Result<Vec<model_config::ModelConfig>, String> {
    app_state
        .model_config_store
        .lock()
        .map(|store| store.list())
        .map_err(|_| String::from("Unable to access model configurations"))
}

#[tauri::command]
fn get_active_model_config(
    app_state: tauri::State<'_, AppState>,
) -> Result<Option<model_config::ModelConfig>, String> {
    app_state
        .model_config_store
        .lock()
        .map(|store| store.active())
        .map_err(|_| String::from("Unable to access model configurations"))
}

#[tauri::command]
fn create_model_config(
    app_state: tauri::State<'_, AppState>,
    payload: model_config::ModelConfigInput,
) -> Result<model_config::ModelConfig, String> {
    let config = with_model_config_store(&app_state, |store| store.create(payload))?;
    save_model_config_store(&app_state)?;
    Ok(config)
}

#[tauri::command]
fn update_model_config(
    app_state: tauri::State<'_, AppState>,
    payload: model_config::ModelConfigUpdateInput,
) -> Result<model_config::ModelConfig, String> {
    let config = with_model_config_store(&app_state, |store| store.update(payload))?;
    save_model_config_store(&app_state)?;
    Ok(config)
}

#[tauri::command]
fn delete_model_config(
    app_state: tauri::State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    with_model_config_store(&app_state, |store| store.delete(&id))?;
    save_model_config_store(&app_state)
}

#[tauri::command]
fn set_active_model_config(
    app_state: tauri::State<'_, AppState>,
    id: String,
) -> Result<model_config::ModelConfig, String> {
    let config = with_model_config_store(&app_state, |store| store.set_active(&id))?;
    save_model_config_store(&app_state)?;
    Ok(config)
}

#[tauri::command]
async fn test_model_config(
    app_state: tauri::State<'_, AppState>,
    payload: model_config::ModelConfigInput,
) -> Result<remote_models::ModelTestResult, String> {
    Ok(remote_models::test_model_config(&payload, app_state.settings.timeout_ms).await)
}

#[tauri::command]
async fn fetch_models_for_config(
    app_state: tauri::State<'_, AppState>,
    payload: model_config::ModelConfigInput,
) -> Result<remote_models::ModelListResponse, String> {
    remote_models::fetch_models_for_config(&payload, app_state.settings.timeout_ms).await
}

#[tauri::command]
fn get_history(
    app_state: tauri::State<'_, AppState>,
) -> Result<Vec<persistence::HistoryEntry>, String> {
    app_state
        .history
        .lock()
        .map(|history| history.clone())
        .map_err(|_| String::from("Unable to access history"))
}

#[tauri::command]
fn clear_history(app_state: tauri::State<'_, AppState>) -> Result<(), String> {
    let mut history = app_state
        .history
        .lock()
        .map_err(|_| String::from("Unable to access history"))?;
    history.clear();
    app_state.persistence.clear_history()?;
    Ok(())
}

#[tauri::command]
async fn run_action(
    app_state: tauri::State<'_, AppState>,
    input: String,
    action: String,
) -> Result<Vec<ai::types::AiResult>, String> {
    let provider_config = resolve_active_provider_config(&app_state)?;

    if let Ok(mut last_action) = app_state.last_action.lock() {
        *last_action = action.clone();
    }
    remember_input(&app_state, &input);
    persist_action_preferences(&app_state);

    let results = app_state
        .assistant
        .run_action(provider_config, input.clone(), &action)
        .await?;
    let entry = persistence::HistoryEntry::new(input, action, results.clone());

    if let Ok(mut history) = app_state.history.lock() {
        history.insert(0, entry);
        persistence::trim_history(&mut history);
        let _ = app_state.persistence.save_history(&history);
    }

    Ok(results)
}

#[tauri::command]
async fn run_suggestion_action(
    app_state: tauri::State<'_, AppState>,
    source_text: String,
    action_id: String,
) -> Result<Vec<ai::types::AiResult>, String> {
    let provider_config = resolve_active_provider_config(&app_state)?;

    if let Ok(mut last_action) = app_state.last_suggestion_action.lock() {
        *last_action = action_id.clone();
    }
    remember_input(&app_state, &source_text);
    persist_action_preferences(&app_state);

    app_state
        .assistant
        .run_suggestion_action(provider_config, source_text, &action_id)
        .await
}

#[tauri::command]
fn list_actions(app_state: tauri::State<'_, AppState>) -> Result<Vec<ai::ActionConfig>, String> {
    Ok(app_state.assistant.actions().to_vec())
}

#[tauri::command]
fn get_suggestion_actions(
    app_state: tauri::State<'_, AppState>,
) -> Result<Vec<ai::ActionConfig>, String> {
    Ok(app_state.assistant.suggestion_actions().to_vec())
}

#[tauri::command]
fn copy_result(app_state: tauri::State<'_, AppState>, text: String) -> Result<(), String> {
    let restore_request = write_result_to_clipboard(&app_state.settings, &text)?;
    schedule_clipboard_restore(restore_request, COPY_CLIPBOARD_RESTORE_DELAY);
    Ok(())
}

#[tauri::command]
fn paste_result(
    app: tauri::AppHandle,
    app_state: tauri::State<'_, AppState>,
    text: String,
) -> Result<(), String> {
    paste_text_to_target(&app, &app_state, &text)
}

#[tauri::command]
fn accept_suggestion(
    app: tauri::AppHandle,
    app_state: tauri::State<'_, AppState>,
    text: String,
) -> Result<(), String> {
    paste_text_to_target(&app, &app_state, &text)
}

#[tauri::command]
fn open_assistant_window(
    app: tauri::AppHandle,
    app_state: tauri::State<'_, AppState>,
    input: Option<String>,
) -> Result<(), String> {
    open_assistant_flow(&app, &app_state, input)
}

#[tauri::command]
fn open_suggestion_window(
    app: tauri::AppHandle,
    app_state: tauri::State<'_, AppState>,
    source_text: Option<String>,
) -> Result<(), String> {
    open_suggestion_flow(&app, &app_state, source_text, false)
}

#[tauri::command]
fn close_window(app: tauri::AppHandle) -> Result<(), String> {
    hide_window(&app, MAIN_WINDOW_LABEL);
    Ok(())
}

#[tauri::command]
fn close_suggestion_window(app: tauri::AppHandle) -> Result<(), String> {
    hide_window(&app, SUGGESTION_WINDOW_LABEL);
    Ok(())
}

#[tauri::command]
fn get_foreground_app_info(
    app: tauri::AppHandle,
    app_state: tauri::State<'_, AppState>,
) -> Result<app_context::ForegroundAppInfo, String> {
    let foreground_window = clipboard::current_foreground_window();

    if is_internal_window(&app, foreground_window) {
        return app_state
            .last_app_info
            .lock()
            .map_err(|_| String::from("Unable to access the last app context"))?
            .clone()
            .ok_or_else(|| String::from("No captured app context is available yet."));
    }

    let app_info = app_state.app_context.describe_foreground_app()?;
    remember_app_info(&app_state, app_info.clone());
    Ok(app_info)
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_app_bootstrap,
            get_model_configs,
            get_active_model_config,
            create_model_config,
            update_model_config,
            delete_model_config,
            set_active_model_config,
            test_model_config,
            fetch_models_for_config,
            get_history,
            clear_history,
            list_actions,
            get_suggestion_actions,
            run_action,
            run_suggestion_action,
            copy_result,
            paste_result,
            accept_suggestion,
            open_assistant_window,
            open_suggestion_window,
            close_window,
            close_suggestion_window,
            get_foreground_app_info
        ])
        .setup(|app| {
            let loaded = persistence::AppPersistence::initialize(&app.handle().clone())?;
            let assistant = ai::AssistantRuntime::load()?;
            let app_context = app_context::AppContextRuntime::load()?;
            let default_action = assistant.default_action_id();
            let default_suggestion_action = assistant.default_suggestion_action_id();
            let initial_last_action = if loaded.settings.remember_last_action {
                assistant.resolve_action_id(loaded.assistant_state.last_action.as_deref())
            } else {
                let _ = loaded
                    .storage
                    .save_assistant_state(&persistence::AssistantStateFile::default());
                default_action
            };
            let initial_last_suggestion_action = if loaded.settings.remember_last_action {
                assistant.resolve_suggestion_action_id(
                    loaded.assistant_state.last_suggestion_action.as_deref(),
                )
            } else {
                default_suggestion_action
            };
            let initial_last_input = loaded
                .history
                .first()
                .map(|entry| entry.input_text.clone())
                .unwrap_or_default();

            app.manage(AppState {
                assistant,
                app_context,
                settings: loaded.settings,
                persistence: loaded.storage,
                model_config_store: Mutex::new(loaded.model_config_store),
                history: Mutex::new(loaded.history),
                last_target_window: Mutex::new(None),
                last_action: Mutex::new(initial_last_action),
                last_suggestion_action: Mutex::new(initial_last_suggestion_action),
                last_input: Mutex::new(initial_last_input),
                last_app_info: Mutex::new(None),
            });

            let app_handle = app.handle().clone();
            let settings = {
                let state = app_handle.state::<AppState>();
                state.settings.clone()
            };

            hotkey::start(
                hotkey::HotkeyConfig {
                    auto_suggestion: settings.suggestion_auto_trigger,
                    auto_suggestion_pause_ms: settings.suggestion_pause_ms,
                },
                move |trigger| {
                    let state = app_handle.state::<AppState>();
                    let result = match trigger {
                        hotkey::HotkeyTrigger::Assistant => {
                            open_assistant_flow(&app_handle, &state, None)
                        }
                        hotkey::HotkeyTrigger::SuggestionManual => {
                            open_suggestion_flow(&app_handle, &state, None, false)
                        }
                        hotkey::HotkeyTrigger::SuggestionAuto => {
                            open_suggestion_flow(&app_handle, &state, None, true)
                        }
                    };

                    if let Err(error) = result {
                        eprintln!("Hotkey handling failed: {error}");
                    }
                },
            )?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(window.label(), MAIN_WINDOW_LABEL | SUGGESTION_WINDOW_LABEL)
                && matches!(event, WindowEvent::Focused(false))
            {
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Tauri application");
}

fn open_assistant_flow(
    app: &tauri::AppHandle,
    app_state: &AppState,
    provided_input: Option<String>,
) -> Result<(), String> {
    let prepared = prepare_input(app, app_state, provided_input)?;
    remember_input(app_state, &prepared.text);

    hide_window(app, SUGGESTION_WINDOW_LABEL);
    show_window(app, MAIN_WINDOW_LABEL)?;

    let last_action = app_state
        .last_action
        .lock()
        .map(|action| action.clone())
        .unwrap_or_else(|_| app_state.assistant.default_action_id());
    let payload = AssistantOpenedPayload {
        input: prepared.text,
        last_action,
    };

    app.emit_to(MAIN_WINDOW_LABEL, "assistant://opened", payload)
        .map_err(|error| format!("Unable to open assistant mode: {error}"))
}

fn open_suggestion_flow(
    app: &tauri::AppHandle,
    app_state: &AppState,
    provided_source_text: Option<String>,
    auto_triggered: bool,
) -> Result<(), String> {
    if auto_triggered
        && (window_visible(app, MAIN_WINDOW_LABEL) || window_visible(app, SUGGESTION_WINDOW_LABEL))
    {
        return Ok(());
    }

    let prepared = prepare_input(app, app_state, provided_source_text)?;
    if auto_triggered && prepared.text.trim().is_empty() {
        return Ok(());
    }

    remember_input(app_state, &prepared.text);

    let remembered_action = app_state
        .last_suggestion_action
        .lock()
        .map(|action| action.clone())
        .unwrap_or_else(|_| app_state.assistant.default_suggestion_action_id());
    let last_action = app_state.app_context.resolve_suggestion_action(
        prepared.app_info.as_ref(),
        app_state.assistant.suggestion_actions(),
        Some(&remembered_action),
    );

    hide_window(app, MAIN_WINDOW_LABEL);
    show_window(app, SUGGESTION_WINDOW_LABEL)?;

    let payload = SuggestionOpenedPayload {
        source_text: prepared.text,
        last_action,
        capture_source: prepared.source,
        app_info: prepared.app_info,
        auto_triggered,
    };

    app.emit_to(SUGGESTION_WINDOW_LABEL, "suggestion://opened", payload)
        .map_err(|error| format!("Unable to open suggestion mode: {error}"))
}

fn prepare_input(
    app: &tauri::AppHandle,
    app_state: &AppState,
    provided_input: Option<String>,
) -> Result<PreparedInput, String> {
    let foreground_window = clipboard::current_foreground_window();
    let is_internal_foreground = is_internal_window(app, foreground_window);
    let app_info = if is_internal_foreground {
        app_state
            .last_app_info
            .lock()
            .map_err(|_| String::from("Unable to access the last app context"))?
            .clone()
    } else {
        match app_state.app_context.describe_foreground_app() {
            Ok(info) => {
                remember_app_info(app_state, info.clone());
                Some(info)
            }
            Err(_) => app_state
                .last_app_info
                .lock()
                .map_err(|_| String::from("Unable to access the last app context"))?
                .clone(),
        }
    };

    if !is_internal_foreground {
        if let Ok(mut last_target_window) = app_state.last_target_window.lock() {
            *last_target_window = Some(foreground_window);
        }
    }

    if let Some(text) = normalize_nonempty(provided_input.as_deref()) {
        return Ok(PreparedInput {
            text,
            source: CaptureSource::Provided,
            app_info,
        });
    }

    if !is_internal_foreground {
        let captured = clipboard::capture_selected_text_with_fallback()?;
        if !captured.text.is_empty() {
            let source = match captured.kind {
                clipboard::CapturedTextKind::Selection => CaptureSource::Selection,
                clipboard::CapturedTextKind::Clipboard => CaptureSource::Clipboard,
                clipboard::CapturedTextKind::Empty => CaptureSource::Empty,
            };

            return Ok(PreparedInput {
                text: captured.text,
                source,
                app_info,
            });
        }
    }

    let last_input = app_state
        .last_input
        .lock()
        .map_err(|_| String::from("Unable to access the last input"))?
        .clone();
    if let Some(text) = normalize_nonempty(Some(&last_input)) {
        return Ok(PreparedInput {
            text,
            source: CaptureSource::LastInput,
            app_info,
        });
    }

    let history_fallback = app_state
        .history
        .lock()
        .map_err(|_| String::from("Unable to access history"))?
        .first()
        .map(|entry| entry.input_text.clone())
        .unwrap_or_default();
    if let Some(text) = normalize_nonempty(Some(&history_fallback)) {
        return Ok(PreparedInput {
            text,
            source: CaptureSource::History,
            app_info,
        });
    }

    Ok(PreparedInput {
        text: String::new(),
        source: CaptureSource::Empty,
        app_info,
    })
}

fn paste_text_to_target(
    app: &tauri::AppHandle,
    app_state: &AppState,
    text: &str,
) -> Result<(), String> {
    let restore_request = write_result_to_clipboard(&app_state.settings, text)?;
    hide_window(app, MAIN_WINDOW_LABEL);
    hide_window(app, SUGGESTION_WINDOW_LABEL);

    let target = *app_state
        .last_target_window
        .lock()
        .map_err(|_| String::from("Unable to access the last target window"))?;

    match target {
        Some(hwnd) if hwnd != 0 => {
            if let Err(error) = clipboard::paste_to_window(hwnd) {
                schedule_clipboard_restore(restore_request, Duration::ZERO);
                return Err(error);
            }
            schedule_clipboard_restore(restore_request, PASTE_CLIPBOARD_RESTORE_DELAY);
            Ok(())
        }
        _ => {
            schedule_clipboard_restore(restore_request, Duration::ZERO);
            Err(String::from(
                "No active target app was captured before opening the assistant.",
            ))
        }
    }
}

fn persist_action_preferences(app_state: &AppState) {
    if !app_state.settings.remember_last_action {
        return;
    }

    let assistant_action = app_state
        .last_action
        .lock()
        .map(|action| action.clone())
        .unwrap_or_else(|_| app_state.assistant.default_action_id());
    let suggestion_action = app_state
        .last_suggestion_action
        .lock()
        .map(|action| action.clone())
        .unwrap_or_else(|_| app_state.assistant.default_suggestion_action_id());

    let _ = app_state
        .persistence
        .save_assistant_state(&persistence::AssistantStateFile {
            last_action: Some(assistant_action),
            last_suggestion_action: Some(suggestion_action),
        });
}

fn resolve_active_provider_config(app_state: &AppState) -> Result<ai::provider::ProviderConfig, String> {
    let active_config = app_state
        .model_config_store
        .lock()
        .map_err(|_| String::from("Unable to access model configurations"))?
        .active()
        .ok_or_else(no_active_model_message)?;

    Ok(active_config.to_provider_config(
        app_state.settings.timeout_ms,
        app_state.settings.max_results,
    ))
}

fn save_model_config_store(app_state: &AppState) -> Result<(), String> {
    let snapshot = app_state
        .model_config_store
        .lock()
        .map_err(|_| String::from("Unable to access model configurations"))?
        .clone()
        .sanitize();

    app_state.persistence.save_model_config_store(&snapshot)?;

    if let Ok(mut store) = app_state.model_config_store.lock() {
        *store = snapshot;
    }

    Ok(())
}

fn with_model_config_store<T>(
    app_state: &AppState,
    f: impl FnOnce(&mut model_config::ModelConfigStoreFile) -> Result<T, String>,
) -> Result<T, String> {
    let mut store = app_state
        .model_config_store
        .lock()
        .map_err(|_| String::from("Unable to access model configurations"))?;

    f(&mut store)
}

fn no_active_model_message() -> String {
    String::from("No model configured. Please add and select a model configuration first.")
}

fn remember_input(app_state: &AppState, text: &str) {
    if let Some(text) = normalize_nonempty(Some(text)) {
        if let Ok(mut last_input) = app_state.last_input.lock() {
            *last_input = text;
        }
    }
}

fn remember_app_info(app_state: &AppState, app_info: app_context::ForegroundAppInfo) {
    if let Ok(mut last_app_info) = app_state.last_app_info.lock() {
        *last_app_info = Some(app_info);
    }
}

fn hide_window(app: &tauri::AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.hide();
    }
}

fn show_window(app: &tauri::AppHandle, label: &str) -> Result<(), String> {
    let window = app
        .get_webview_window(label)
        .ok_or_else(|| format!("Unable to find the {label} window."))?;
    position_window(&window).map_err(|error| format!("Unable to position the {label} window: {error}"))?;
    window
        .show()
        .map_err(|error| format!("Unable to show the {label} window: {error}"))?;
    window
        .set_focus()
        .map_err(|error| format!("Unable to focus the {label} window: {error}"))?;
    Ok(())
}

fn window_visible(app: &tauri::AppHandle, label: &str) -> bool {
    app.get_webview_window(label)
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false)
}

fn is_internal_window(app: &tauri::AppHandle, hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }

    [MAIN_WINDOW_LABEL, SUGGESTION_WINDOW_LABEL]
        .into_iter()
        .filter_map(|label| app.get_webview_window(label))
        .filter_map(|window| window.hwnd().ok())
        .any(|candidate| candidate.0 as isize == hwnd)
}

fn normalize_nonempty(value: Option<&str>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn write_result_to_clipboard(
    settings: &persistence::AppSettings,
    text: &str,
) -> Result<Option<ClipboardRestoreRequest>, String> {
    let restore_request = if settings.restore_clipboard {
        Some(ClipboardRestoreRequest {
            snapshot: clipboard::capture_snapshot(),
            expected_sequence: 0,
        })
    } else {
        None
    };

    clipboard::write_text(text)?;

    Ok(restore_request.map(|request| ClipboardRestoreRequest {
        expected_sequence: clipboard::clipboard_sequence_number(),
        ..request
    }))
}

fn schedule_clipboard_restore(request: Option<ClipboardRestoreRequest>, delay: Duration) {
    let Some(request) = request else {
        return;
    };

    clipboard::schedule_restore(request.snapshot, request.expected_sequence, delay);
}

fn position_window(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    if let Some(monitor) = window.current_monitor()? {
        let monitor_size = monitor.size();
        let monitor_position = monitor.position();
        let window_size = window.outer_size()?;

        let x = monitor_position.x + ((monitor_size.width as i32 - window_size.width as i32) / 2);
        let y = monitor_position.y + ((monitor_size.height as i32 - window_size.height as i32) / 2);

        window.set_position(Position::Physical(PhysicalPosition::new(x, y)))?;
    }

    Ok(())
}
