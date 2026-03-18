use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Sender},
        Arc, OnceLock,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use windows::Win32::{
    Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::VK_MENU,
        WindowsAndMessaging::{
            CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
            UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_ALTDOWN, MSG, WH_KEYBOARD_LL,
            WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
        },
    },
};

const VK_SPACE_CODE: u32 = 0x20;
const VK_OEM_6_CODE: u32 = 0xDD;
const AUTO_TRIGGER_POLL_INTERVAL: Duration = Duration::from_millis(220);
const MIN_AUTO_TRIGGER_PAUSE_MS: u64 = 900;

static HOTKEY_TX: OnceLock<Sender<HotkeyTrigger>> = OnceLock::new();
static ASSISTANT_HOTKEY_ACTIVE: AtomicBool = AtomicBool::new(false);
static SUGGESTION_HOTKEY_ACTIVE: AtomicBool = AtomicBool::new(false);
static AUTO_TRIGGER_ENABLED: AtomicBool = AtomicBool::new(false);
static LAST_TYPING_ACTIVITY_MS: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug)]
pub enum HotkeyTrigger {
    Assistant,
    SuggestionManual,
    SuggestionAuto,
}

#[derive(Clone, Copy, Debug)]
pub struct HotkeyConfig {
    pub auto_suggestion: bool,
    pub auto_suggestion_pause_ms: u64,
}

pub fn start<F>(config: HotkeyConfig, on_trigger: F) -> Result<(), String>
where
    F: Fn(HotkeyTrigger) + Send + Sync + 'static,
{
    let (tx, rx) = mpsc::channel();
    HOTKEY_TX
        .set(tx)
        .map_err(|_| String::from("Hotkey listener was already started"))?;

    AUTO_TRIGGER_ENABLED.store(config.auto_suggestion, Ordering::SeqCst);

    let callback = Arc::new(on_trigger);
    let worker = Arc::clone(&callback);

    thread::spawn(move || {
        while let Ok(trigger) = rx.recv() {
            worker(trigger);
        }
    });

    if config.auto_suggestion {
        start_auto_trigger_worker(config.auto_suggestion_pause_ms.max(MIN_AUTO_TRIGGER_PAUSE_MS));
    }

    thread::spawn(move || unsafe {
        let module = match GetModuleHandleW(None) {
            Ok(module) => module,
            Err(error) => {
                eprintln!("Unable to get module handle: {error}");
                return;
            }
        };

        let hook = match SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(keyboard_proc),
            Some(HINSTANCE(module.0)),
            0,
        ) {
            Ok(hook) => hook,
            Err(error) => {
                eprintln!("Unable to register global hotkey hook: {error}");
                return;
            }
        };

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).into() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }

        let _ = UnhookWindowsHookEx(hook);
    });

    Ok(())
}

fn start_auto_trigger_worker(pause_ms: u64) {
    thread::spawn(move || {
        let mut last_emitted_activity_ms = 0u64;

        loop {
            thread::sleep(AUTO_TRIGGER_POLL_INTERVAL);

            if !AUTO_TRIGGER_ENABLED.load(Ordering::SeqCst) {
                continue;
            }

            let last_activity_ms = LAST_TYPING_ACTIVITY_MS.load(Ordering::SeqCst);
            if last_activity_ms == 0 || last_activity_ms == last_emitted_activity_ms {
                continue;
            }

            if current_timestamp_ms().saturating_sub(last_activity_ms) < pause_ms {
                continue;
            }

            last_emitted_activity_ms = last_activity_ms;
            send_trigger(HotkeyTrigger::SuggestionAuto);
        }
    });
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let keyboard = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let message = wparam.0 as u32;
        let is_key_down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
        let is_key_up = message == WM_KEYUP || message == WM_SYSKEYUP;
        let alt_is_down = keyboard.flags.0 & LLKHF_ALTDOWN.0 != 0;
        let is_space = keyboard.vkCode == VK_SPACE_CODE;
        let is_bracket = keyboard.vkCode == VK_OEM_6_CODE;
        let is_alt = keyboard.vkCode == VK_MENU.0 as u32;

        if is_key_down && is_space && alt_is_down {
            if !ASSISTANT_HOTKEY_ACTIVE.swap(true, Ordering::SeqCst) {
                send_trigger(HotkeyTrigger::Assistant);
            }

            return LRESULT(1);
        }

        if is_key_down && is_bracket && alt_is_down {
            if !SUGGESTION_HOTKEY_ACTIVE.swap(true, Ordering::SeqCst) {
                send_trigger(HotkeyTrigger::SuggestionManual);
            }

            return LRESULT(1);
        }

        if is_key_down
            && AUTO_TRIGGER_ENABLED.load(Ordering::SeqCst)
            && !alt_is_down
            && is_typing_key(keyboard.vkCode)
        {
            LAST_TYPING_ACTIVITY_MS.store(current_timestamp_ms(), Ordering::SeqCst);
        }

        if is_key_up && (is_space || is_alt) {
            ASSISTANT_HOTKEY_ACTIVE.store(false, Ordering::SeqCst);
        }

        if is_key_up && (is_bracket || is_alt) {
            SUGGESTION_HOTKEY_ACTIVE.store(false, Ordering::SeqCst);
        }
    }

    CallNextHookEx(None, code, wparam, lparam)
}

fn send_trigger(trigger: HotkeyTrigger) {
    if let Some(sender) = HOTKEY_TX.get() {
        let _ = sender.send(trigger);
    }
}

fn is_typing_key(vk_code: u32) -> bool {
    matches!(vk_code, 0x08 | 0x09 | 0x0D | 0x20 | 0x2E)
        || (0x30..=0x39).contains(&vk_code)
        || (0x41..=0x5A).contains(&vk_code)
        || (0x60..=0x6F).contains(&vk_code)
        || (0xBA..=0xC0).contains(&vk_code)
        || (0xDB..=0xDF).contains(&vk_code)
}

fn current_timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
