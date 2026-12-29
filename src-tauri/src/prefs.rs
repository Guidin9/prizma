//! What Prizma does on its own (`prefs.json`): overall brightness, going dark, scenes per program.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Show `scene` while the program `exe` is in front.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Rule {
    /// file name, lower case (`game.exe`)
    pub exe: String,
    /// name of a saved scene
    pub scene: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Prefs {
    /// scales every live scene, 0.1..1
    pub brightness: f32,
    /// go dark while the screen is switched off
    pub dark_with_screen: bool,
    /// go dark while Windows is locked
    pub dark_on_lock: bool,
    /// go dark after this many minutes without input; 0 = never
    pub idle_min: u32,
    pub rules: Vec<Rule>,
}

impl Default for Prefs {
    fn default() -> Self {
        // the keyboard never goes dark before the screen does unless the user asks for it
        Prefs { brightness: 1.0, dark_with_screen: true, dark_on_lock: false, idle_min: 0, rules: Vec::new() }
    }
}

impl Prefs {
    /// Values the rest of Prizma can rely on, whatever the file or the window sent.
    pub fn tidy(mut self) -> Self {
        self.brightness = if self.brightness.is_finite() { self.brightness.clamp(0.1, 1.0) } else { 1.0 };
        self.idle_min = self.idle_min.min(240);
        for r in &mut self.rules {
            r.exe = r.exe.trim().rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
            if !r.exe.is_empty() && !r.exe.ends_with(".exe") {
                r.exe.push_str(".exe");
            }
        }
        let mut seen = Vec::new();
        self.rules.retain(|r| {
            let keep = !r.exe.is_empty() && !r.scene.is_empty() && !seen.contains(&r.exe);
            seen.push(r.exe.clone());
            keep
        });
        self
    }

    pub fn rule_for(&self, exe: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.exe == exe)
    }
}

pub fn load(path: &Path) -> Prefs {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str::<Prefs>(&s).ok()).unwrap_or_default().tidy()
}

pub fn store(path: &Path, p: &Prefs) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(p)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_tidied() {
        let rule = |e: &str, s: &str| Rule { exe: e.into(), scene: s.into() };
        let p = Prefs { brightness: 7.0, rules: vec![rule(r" C:\Games\Game.EXE ", "A"), rule("game", "B"), rule("", "C"), rule("x", "")], ..Default::default() }.tidy();
        assert_eq!(p.rules, vec![rule("game.exe", "A")]);
        assert_eq!(p.brightness, 1.0);
        assert!(p.rule_for("game.exe").is_some());
    }

    #[test]
    fn old_or_partial_file_gets_defaults() {
        let p: Prefs = serde_json::from_str(r#"{"idle_min":3}"#).unwrap();
        assert_eq!(p, Prefs { idle_min: 3, ..Default::default() });
    }

    #[test]
    fn stays_lit_while_the_screen_is_on_by_default() {
        let p = Prefs::default();
        assert!(p.idle_min == 0 && !p.dark_on_lock && p.dark_with_screen);
    }
}
