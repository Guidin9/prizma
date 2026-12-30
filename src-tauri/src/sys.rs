//! Small read-only questions to Windows: is anyone at the PC, which program is in front, and how
//! busy the machine is.

use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::ffi::c_void;
use std::sync::{Arc, Once};
use std::thread;
use std::time::Duration;
use windows::core::{w, PWSTR};
use windows::core::BOOL;
use windows::Wdk::System::SystemServices::RtlGetVersion;
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, LPARAM};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};
use windows::Win32::System::Power::{PowerSettingRegisterNotification, DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, POWERBROADCAST_SETTING};
use windows::Win32::System::RemoteDesktop::{
    WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW, WTS_CURRENT_SESSION,
};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount, GlobalMemoryStatusEx, MEMORYSTATUSEX, OSVERSIONINFOW};
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::System::Threading::{
    GetSystemTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayoutList, GetLastInputInfo, HKL, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, DEVICE_NOTIFY_CALLBACK, PBT_POWERSETTINGCHANGE,
};

/// Minutes since midnight, local time.
pub fn minute_of_day() -> u16 {
    let t = unsafe { GetLocalTime() };
    t.wHour * 60 + t.wMinute
}

/// The user types Turkish: one of the keyboard layouts set up in Windows is.
pub fn types_turkish() -> bool {
    let mut list = [HKL::default(); 32];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut list)) } as usize;
    list[..n.min(32)].iter().any(|h| h.0 as usize & 0xFFFF == 0x041F)
}

/// Seconds since the last key press or mouse movement.
pub fn idle_secs() -> u32 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if !GetLastInputInfo(&mut info).as_bool() {
            return 0;
        }
        GetTickCount().wrapping_sub(info.dwTime) / 1000
    }
}

static SCREEN_OFF: AtomicBool = AtomicBool::new(false);

/// Windows switched the screen off. A screen that is only dimmed still counts as on.
pub fn screen_off() -> bool {
    unsafe extern "system" fn changed(_: *const c_void, kind: u32, setting: *const c_void) -> u32 {
        if kind == PBT_POWERSETTINGCHANGE && !setting.is_null() {
            let s = &*(setting as *const POWERBROADCAST_SETTING);
            if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE && s.DataLength >= 4 {
                // 0 off, 1 on, 2 dimmed
                SCREEN_OFF.store(std::ptr::read_unaligned(s.Data.as_ptr() as *const u32) == 0, Ordering::Relaxed);
            }
        }
        0
    }
    // Windows reports the state once right away and then every change, for as long as Prizma runs
    static ASKED: Once = Once::new();
    ASKED.call_once(|| {
        let to = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS { Callback: Some(changed), Context: std::ptr::null_mut() }));
        let mut handle = std::ptr::null_mut();
        let _ = unsafe { PowerSettingRegisterNotification(&GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_CALLBACK, HANDLE(to as *mut _ as *mut c_void), &mut handle) };
    });
    SCREEN_OFF.load(Ordering::Relaxed)
}

/// The Windows session is locked. (Asked from the session itself, so a UAC prompt does not count.)
pub fn locked() -> bool {
    const WTS_SESSIONSTATE_LOCK: i32 = 0;
    let mut buf = PWSTR::null();
    let mut len = 0u32;
    unsafe {
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut buf, &mut len).is_err() || buf.is_null() {
            return false;
        }
        let mut res = false;
        if len as usize >= size_of::<WTSINFOEXW>() {
            let info = std::ptr::read_unaligned(buf.0 as *const WTSINFOEXW);
            res = info.Level == 1 && info.Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK;
        }
        WTSFreeMemory(buf.0 as *mut _);
        res
    }
}

/// File name of the program in front, lower case (`game.exe`). An open tray menu belongs to a hidden
/// window and does not count as another program.
pub fn foreground_exe() -> Option<String> {
    let w = unsafe { GetForegroundWindow() };
    if unsafe { IsWindowVisible(w) }.as_bool() { exe_of(w) } else { None }
}

/// Programs with a visible, titled window, sorted.
pub fn window_programs() -> Vec<String> {
    unsafe extern "system" fn each(w: HWND, out: LPARAM) -> BOOL {
        if IsWindowVisible(w).as_bool() && GetWindowTextLengthW(w) > 0 {
            if let Some(exe) = exe_of(w) {
                (*(out.0 as *mut Vec<String>)).push(exe);
            }
        }
        true.into()
    }
    let mut out: Vec<String> = Vec::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize)) };
    const SHELL: &[&str] = &["prizma.exe", "explorer.exe", "textinputhost.exe", "applicationframehost.exe", "systemsettings.exe", "shellexperiencehost.exe"];
    out.retain(|e| !SHELL.contains(&e.as_str()));
    out.sort();
    out.dedup();
    out
}

pub fn windows_version() -> String {
    let mut v = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
    let _ = unsafe { RtlGetVersion(&mut v) };
    format!("{}.{}.{}", v.dwMajorVersion, v.dwMinorVersion, v.dwBuildNumber)
}

fn exe_of(window: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(window, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..n as usize]);
        path.rsplit(['\\', '/']).next().map(str::to_lowercase)
    }
}

/// How busy the PC is, 0..1 each.
#[derive(Default, Clone, Copy, Debug)]
pub struct Meters {
    pub cpu: f32,
    pub gpu: f32,
    pub ram: f32,
}

fn cpu_times() -> Option<(u64, u64)> {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()? };
    let v = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    Some((v(idle), v(kernel) + v(user))) // kernel time includes idle time
}

fn ram() -> f32 {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() {
        return 0.0;
    }
    m.dwMemoryLoad as f32 / 100.0
}

/// 3D load of the busiest graphics card, the figure Task Manager shows.
struct Gpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl Gpu {
    fn open() -> Option<Self> {
        let mut g = Gpu { query: PDH_HQUERY::default(), counter: PDH_HCOUNTER::default() };
        unsafe {
            if PdhOpenQueryW(None, 0, &mut g.query) != 0 {
                return None;
            }
            if PdhAddEnglishCounterW(g.query, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut g.counter) != 0 {
                return None; // Drop closes the query
            }
            PdhCollectQueryData(g.query);
        }
        Some(g)
    }

    fn read(&self) -> f32 {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return 0.0;
            }
            let (mut bytes, mut count) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None);
            if bytes == 0 {
                return 0.0;
            }
            // items first, then their names, in one block; u64 keeps it aligned
            let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, Some(items)) != 0 {
                return 0.0;
            }
            let mut cards: Vec<(String, f64)> = Vec::new();
            for it in std::slice::from_raw_parts(items, count as usize) {
                let v = it.FmtValue.Anonymous.doubleValue;
                let luid = card_of(&it.szName.to_string().unwrap_or_default());
                match cards.iter_mut().find(|c| c.0 == luid) {
                    Some(c) => c.1 += v,
                    None => cards.push((luid, v)),
                }
            }
            (cards.iter().fold(0.0f64, |a, c| a.max(c.1)) / 100.0).clamp(0.0, 1.0) as f32
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// `pid_12_luid_0x0_0xABC_phys_0_eng_0_engtype_3D` -> the graphics card part.
fn card_of(instance: &str) -> String {
    let from = instance.find("luid_").unwrap_or(0);
    let to = instance.find("_eng_").unwrap_or(instance.len());
    instance.get(from..to).unwrap_or(instance).to_string()
}

/// Measures once a second, only while `on` (a meter layer is showing).
pub fn spawn_meters(out: Arc<Mutex<Meters>>, on: Arc<AtomicBool>) {
    thread::spawn(move || {
        let mut gpu: Option<Gpu> = None;
        let mut last = None;
        loop {
            if !on.load(Ordering::Relaxed) {
                gpu = None;
                last = None;
                thread::sleep(Duration::from_millis(300));
                continue;
            }
            if gpu.is_none() {
                gpu = Gpu::open();
            }
            let now = cpu_times();
            let cpu = match (last, now) {
                (Some((i0, t0)), Some((i1, t1))) if t1 > t0 => 1.0 - (i1 - i0) as f32 / (t1 - t0) as f32,
                _ => 0.0,
            };
            last = now;
            *out.lock() = Meters { cpu: cpu.clamp(0.0, 1.0), gpu: gpu.as_ref().map_or(0.0, Gpu::read), ram: ram() };
            thread::sleep(Duration::from_secs(1));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_name_is_cut_out() {
        assert_eq!(card_of("pid_12_luid_0x0_0xABC_phys_0_eng_3_engtype_3D"), "luid_0x0_0xABC_phys_0");
        assert_eq!(card_of("odd"), "odd");
    }

    /// `cargo test --lib live_values -- --ignored --nocapture`
    #[test]
    #[ignore = "prints what this PC reports"]
    fn live_values() {
        let (out, on) = (Arc::new(Mutex::new(Meters::default())), Arc::new(AtomicBool::new(true)));
        spawn_meters(out.clone(), on);
        for _ in 0..3 {
            thread::sleep(Duration::from_millis(1500));
            println!("{:?} idle {}s locked {} front {:?}", *out.lock(), idle_secs(), locked(), foreground_exe());
        }
        println!("{:?}\nWindows {}, minute {}, types Turkish {}", window_programs(), windows_version(), minute_of_day(), types_turkish());
    }

    /// Start from the wrong answer: only a report from Windows can put it right.
    #[test]
    #[ignore = "needs a screen that is on"]
    fn windows_reports_the_screen() {
        SCREEN_OFF.store(true, Ordering::Relaxed);
        let on = (0..20).any(|_| {
            thread::sleep(Duration::from_millis(50));
            !screen_off()
        });
        assert!(on);
    }

    #[test]
    fn windows_answers() {
        assert!(ram() > 0.0 && ram() <= 1.0);
        let (idle, total) = cpu_times().unwrap();
        assert!(total >= idle);
        let g = Gpu::open().map_or(0.0, |g| g.read());
        assert!((0.0..=1.0).contains(&g));
    }
}
