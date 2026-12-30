//! Prizma's recent warnings, kept in memory for the diagnostic text, and a note about the last
//! crash. Nothing is sent anywhere and nothing the user types gets in here.

use log::{Level, LevelFilter, Log, Metadata, Record};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::OnceLock;
use windows::Win32::System::SystemInformation::GetLocalTime;

const KEEP: usize = 40;
static LINES: Mutex<VecDeque<(String, u32)>> = Mutex::new(VecDeque::new());
static CRASH: OnceLock<PathBuf> = OnceLock::new();

struct Journal;

impl Log for Journal {
    fn enabled(&self, m: &Metadata) -> bool {
        m.level() <= Level::Warn
    }
    fn log(&self, r: &Record) {
        if self.enabled(r.metadata()) {
            note(&mut LINES.lock(), &clock(), &r.args().to_string());
        }
    }
    fn flush(&self) {}
}

fn clock() -> String {
    let t = unsafe { GetLocalTime() };
    format!("{:02}-{:02} {:02}:{:02}:{:02}", t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// The same message again only counts up, so one failing loop cannot push the others out.
fn note(lines: &mut VecDeque<(String, u32)>, at: &str, msg: &str) {
    if let Some(last) = lines.iter_mut().find(|l| l.0.get(at.len() + 1..) == Some(msg)) {
        last.1 += 1;
        return;
    }
    if lines.len() == KEEP {
        lines.pop_front();
    }
    lines.push_back((format!("{at} {msg}"), 1));
}

/// Start listening. `dir` is where the note about a crash goes.
pub fn start(dir: Option<PathBuf>) {
    if log::set_logger(&Journal).is_ok() {
        log::set_max_level(LevelFilter::Warn);
    }
    if let Some(d) = dir {
        let _ = CRASH.set(d.join("last-crash.txt"));
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(p) = CRASH.get() {
            let _ = std::fs::write(p, format!("{} Prizma {}: {info}\n", clock(), env!("CARGO_PKG_VERSION")));
        }
        before(info);
    }));
}

/// For the diagnostic text; empty when there is nothing to tell.
pub fn report() -> String {
    let mut out = String::new();
    for (line, n) in LINES.lock().iter() {
        out += &if *n > 1 { format!("  {line} (x{n})\n") } else { format!("  {line}\n") };
    }
    if !out.is_empty() {
        out.insert_str(0, "Warnings since Prizma started:\n");
    }
    if let Some(c) = CRASH.get().and_then(|p| std::fs::read_to_string(p).ok()) {
        out += &format!("Last crash:\n  {}\n", c.trim().replace('\n', "\n  "));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_count_and_old_lines_go() {
        let mut l = VecDeque::new();
        note(&mut l, "12-30 10:00:00", "a");
        note(&mut l, "12-30 10:00:01", "a");
        assert_eq!((l.len(), l[0].1), (1, 2));
        for i in 0..KEEP {
            note(&mut l, "12-30 10:00:02", &format!("m{i}"));
        }
        assert_eq!(l.len(), KEEP);
        assert!(l[0].0.ends_with("m0"));
    }
}
