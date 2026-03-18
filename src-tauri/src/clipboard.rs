use std::{
    mem::size_of,
    ptr::copy_nonoverlapping,
    slice, thread,
    time::{Duration, Instant},
};

use windows::Win32::{
    Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
            OpenClipboard, SetClipboardData,
        },
        Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
        Ole::CF_UNICODETEXT,
    },
    UI::{
        Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
            VK_CONTROL,
        },
        WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow, ShowWindow, SW_RESTORE},
    },
};

const CLIPBOARD_OPEN_TIMEOUT: Duration = Duration::from_millis(500);
const COPY_TIMEOUT: Duration = Duration::from_millis(350);
const POLL_INTERVAL: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, Debug)]
pub enum CapturedTextKind {
    Selection,
    Clipboard,
    Empty,
}

#[derive(Clone, Debug)]
pub struct CapturedText {
    pub text: String,
    pub kind: CapturedTextKind,
}

#[derive(Clone)]
pub struct ClipboardSnapshot {
    text: Option<String>,
}

pub fn current_foreground_window() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

pub fn clipboard_sequence_number() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

pub fn capture_snapshot() -> ClipboardSnapshot {
    ClipboardSnapshot {
        text: read_text().ok(),
    }
}

pub fn schedule_restore(snapshot: ClipboardSnapshot, expected_sequence: u32, delay: Duration) {
    thread::spawn(move || {
        thread::sleep(delay);

        if clipboard_sequence_number() != expected_sequence {
            return;
        }

        if let Some(text) = snapshot.text {
            let _ = write_text(&text);
        }
    });
}

pub fn capture_selected_text_with_fallback() -> Result<CapturedText, String> {
    let original_snapshot = capture_snapshot();
    let original_text = original_snapshot.text.clone();
    let previous_sequence = clipboard_sequence_number();

    send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'C' as u16)])?;

    let changed = wait_for_clipboard_change(previous_sequence, COPY_TIMEOUT);
    let captured_text = if changed {
        read_text().unwrap_or_else(|_| original_text.clone().unwrap_or_default())
    } else {
        original_text.clone().unwrap_or_default()
    };
    let captured_text = captured_text.trim().to_string();

    if changed {
        if let Some(text) = original_snapshot.text {
            let _ = write_text(&text);
        }
    }

    let kind = if changed && !captured_text.is_empty() {
        CapturedTextKind::Selection
    } else if !captured_text.is_empty() {
        CapturedTextKind::Clipboard
    } else {
        CapturedTextKind::Empty
    };

    Ok(CapturedText {
        text: captured_text,
        kind,
    })
}

pub fn write_text(text: &str) -> Result<(), String> {
    open_clipboard()?;

    unsafe {
        EmptyClipboard().map_err(|error| format!("Unable to clear clipboard: {error}"))?;

        let wide_text: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let byte_len = wide_text.len() * size_of::<u16>();
        let memory = GlobalAlloc(GMEM_MOVEABLE, byte_len)
            .map_err(|error| format!("Unable to allocate clipboard memory: {error}"))?;

        let locked = GlobalLock(memory) as *mut u16;
        if locked.is_null() {
            let _ = GlobalFree(Some(memory));
            let _ = CloseClipboard();
            return Err(String::from("Unable to lock clipboard memory"));
        }

        copy_nonoverlapping(wide_text.as_ptr(), locked, wide_text.len());
        let _ = GlobalUnlock(memory);

        if let Err(error) = SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(memory.0))) {
            let _ = GlobalFree(Some(memory));
            let _ = CloseClipboard();
            return Err(format!("Unable to set clipboard data: {error}"));
        }

        CloseClipboard().map_err(|error| format!("Unable to close clipboard: {error}"))?;
    }

    Ok(())
}

pub fn paste_to_window(hwnd_value: isize) -> Result<(), String> {
    let hwnd = HWND(hwnd_value as *mut _);

    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        if !SetForegroundWindow(hwnd).as_bool() {
            return Err(last_error("Unable to refocus the target application"));
        }
    }

    thread::sleep(Duration::from_millis(80));
    send_key_combo(&[VK_CONTROL, VIRTUAL_KEY(b'V' as u16)])
}

fn send_key_combo(keys: &[VIRTUAL_KEY]) -> Result<(), String> {
    let mut inputs = Vec::with_capacity(keys.len() * 2);

    for key in keys {
        inputs.push(key_input(*key, false));
    }

    for key in keys.iter().rev() {
        inputs.push(key_input(*key, true));
    }

    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent != inputs.len() as u32 {
        return Err(last_error("Unable to send keyboard input"));
    }

    Ok(())
}

fn key_input(key: VIRTUAL_KEY, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: 0,
                dwFlags: if key_up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn open_clipboard() -> Result<(), String> {
    let deadline = Instant::now() + CLIPBOARD_OPEN_TIMEOUT;

    loop {
        let opened = unsafe { OpenClipboard(None) };
        if opened.is_ok() {
            return Ok(());
        }

        if Instant::now() >= deadline {
            return Err(last_error("Unable to open clipboard"));
        }

        thread::sleep(POLL_INTERVAL);
    }
}

fn wait_for_clipboard_change(previous_sequence: u32, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;

    while Instant::now() < deadline {
        if clipboard_sequence_number() != previous_sequence {
            return true;
        }

        thread::sleep(POLL_INTERVAL);
    }

    false
}

fn read_text() -> Result<String, String> {
    open_clipboard()?;

    unsafe {
        let handle = GetClipboardData(u32::from(CF_UNICODETEXT.0))
            .map_err(|error| format!("Unable to access clipboard text: {error}"))?;
        let memory = HGLOBAL(handle.0);
        let locked = GlobalLock(memory) as *const u16;

        if locked.is_null() {
            let _ = CloseClipboard();
            return Err(last_error("Unable to lock clipboard text"));
        }

        let mut length = 0usize;
        while *locked.add(length) != 0 {
            length += 1;
        }

        let text = String::from_utf16_lossy(slice::from_raw_parts(locked, length));

        let _ = GlobalUnlock(memory);
        CloseClipboard().map_err(|error| format!("Unable to close clipboard: {error}"))?;

        Ok(text)
    }
}

fn last_error(context: &str) -> String {
    format!("{context}: {}", windows::core::Error::from_thread())
}
