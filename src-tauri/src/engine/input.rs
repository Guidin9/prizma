//! Passive low-level keyboard hook: only observes key presses for reactive effects, and exists
//! only while one of them is showing. Every event is passed on unchanged with CallNextHookEx;
//! injected events are ignored.

use parking_lot::Mutex;
use std::collections::HashSet;
use std::sync::{mpsc, OnceLock};
use std::thread;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, LLKHF_EXTENDED,
    LLKHF_INJECTED, MSG, PM_NOREMOVE, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

/// A key went down or up: scan code (bit 8 = extended), virtual key, down.
type Callback = Box<dyn Fn(u16, u16, bool) + Send + Sync>;
static CALLBACK: OnceLock<Callback> = OnceLock::new();
static DOWN: Mutex<Option<HashSet<u16>>> = Mutex::new(None);
/// Thread that holds the hook; `None` = no hook in the system.
static THREAD: Mutex<Option<u32>> = Mutex::new(None);

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        if kb.flags.0 & LLKHF_INJECTED.0 == 0 {
            let sc = (kb.scanCode as u16 & 0xFF) | if kb.flags.0 & LLKHF_EXTENDED.0 != 0 { 0x100 } else { 0 };
            let change = match wparam.0 as u32 {
                // auto-repeat is not another press
                WM_KEYDOWN | WM_SYSKEYDOWN => DOWN.lock().get_or_insert_with(HashSet::new).insert(sc).then_some(true),
                WM_KEYUP | WM_SYSKEYUP => {
                    DOWN.lock().get_or_insert_with(HashSet::new).remove(&sc);
                    Some(false)
                }
                _ => None,
            };
            if let (Some(down), Some(cb)) = (change, CALLBACK.get()) {
                cb(sc, kb.vkCode as u16, down);
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// Who gets the keys. Only the first call counts.
pub fn listen(cb: impl Fn(u16, u16, bool) + Send + Sync + 'static) {
    let _ = CALLBACK.set(Box::new(cb));
}

/// Put the hook in place or take it out of the system again.
pub fn set(on: bool) {
    let mut t = THREAD.lock();
    match (*t, on) {
        (None, true) => {
            let (tx, rx) = mpsc::channel();
            thread::spawn(move || unsafe {
                let mut msg = MSG::default();
                // creates this thread's message queue, so a quit sent right away is not lost
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                let module = GetModuleHandleW(None).ok();
                let hook = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), module.map(|m| m.into()), 0) {
                    Ok(h) => h,
                    Err(e) => {
                        log::warn!("keyboard hook could not be installed: {e}");
                        return; // drops `tx`
                    }
                };
                let _ = tx.send(GetCurrentThreadId());
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
                let _ = UnhookWindowsHookEx(hook);
            });
            *t = rx.recv().ok();
        }
        (Some(id), false) => {
            let _ = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            *t = None;
            *DOWN.lock() = None;
        }
        _ => {}
    }
}

/// This key was let go unseen: its next press is a new one.
pub fn forget(sc: u16) {
    if let Some(d) = DOWN.lock().as_mut() {
        d.remove(&sc);
    }
}

/// Is this key still down? A key let go on the lock screen never reaches the hook.
pub fn still_down(vk: u16) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test --lib hook_comes_and_goes -- --ignored`
    #[test]
    #[ignore = "installs a keyboard hook for a moment"]
    fn hook_comes_and_goes() {
        for _ in 0..3 {
            set(true);
            assert!(THREAD.lock().is_some());
            set(true); // already there
            set(false);
            assert!(THREAD.lock().is_none());
        }
    }
}
