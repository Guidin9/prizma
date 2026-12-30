//! What Prizma does on its own (`prefs.json`): overall brightness, going dark, scenes per program
//! and per time of day, status lights.

use crate::engine::status::StatusPrefs;
use serde::{Deserialize, Serialize};

/// Show `scene` while the program `exe` is in front.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Rule {
    /// file name, lower case (`game.exe`)
    pub exe: String,
    /// name of a saved scene
    pub scene: String,
}

/// Show `scene` between two times of day (minutes since midnight). `to` may be the next morning.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TimeRule {
    pub from: u16,
    pub to: u16,
    pub scene: String,
}

impl TimeRule {
    pub fn covers(&self, now: u16) -> bool {
        if self.from <= self.to {
            (self.from..self.to).contains(&now)
        } else {
            now >= self.from || now < self.to
        }
    }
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
    /// the first one that covers the moment counts; a program's scene goes before them
    pub times: Vec<TimeRule>,
    pub status: StatusPrefs,
    /// levels between the LED steps (`colour::Fine`)
    pub fine: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        // the keyboard never goes dark before the screen does unless the user asks for it
        Prefs { brightness: 1.0, dark_with_screen: true, dark_on_lock: false, idle_min: 0, rules: Vec::new(), times: Vec::new(), status: StatusPrefs::default(), fine: false }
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
        // equal times cover nothing; the rule is kept, as the user may be halfway through changing it
        self.times.retain(|t| t.from < 1440 && t.to < 1440 && !t.scene.is_empty());
        self.times.truncate(12);
        self
    }

    /// A scene got another name: what refers to it follows.
    pub fn rename_scene(&mut self, from: &str, to: &str) {
        let names = self.rules.iter_mut().map(|r| &mut r.scene).chain(self.times.iter_mut().map(|t| &mut t.scene));
        names.filter(|n| *n == from).for_each(|n| *n = to.to_string());
    }

    pub fn rule_for(&self, exe: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.exe == exe)
    }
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
    fn times_cross_midnight() {
        let t = |from, to| TimeRule { from, to, scene: "Gece".into() };
        let night = t(22 * 60, 7 * 60);
        assert!(night.covers(23 * 60) && night.covers(0) && night.covers(419));
        assert!(!night.covers(420) && !night.covers(12 * 60) && night.covers(22 * 60));
        assert!(t(60, 120).covers(60) && !t(60, 120).covers(120));
        assert!((0..1440).all(|m| !t(720, 720).covers(m)));
        let p = Prefs { times: vec![night.clone(), t(0, 1440), TimeRule { scene: String::new(), ..night.clone() }], ..Default::default() }.tidy();
        assert_eq!(p.times, vec![night]);
    }

    #[test]
    fn renaming_a_scene_follows_through() {
        let mut p = Prefs { rules: vec![Rule { exe: "a.exe".into(), scene: "Gece".into() }], times: vec![TimeRule { from: 0, to: 9, scene: "Gece".into() }], ..Default::default() };
        p.rename_scene("Gece", "Uyku");
        assert_eq!((p.rules[0].scene.as_str(), p.times[0].scene.as_str()), ("Uyku", "Uyku"));
    }

    #[test]
    fn stays_lit_while_the_screen_is_on_by_default() {
        let p = Prefs::default();
        assert!(p.idle_min == 0 && !p.dark_on_lock && p.dark_with_screen);
    }
}
