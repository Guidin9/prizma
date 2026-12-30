//! The live scene outlives Prizma and the USB cable: what the user left running is kept in
//! `live.json` (app config folder) and started again when Prizma starts (for example at sign-in)
//! and when the keyboard is plugged back in. The keyboard itself forgets host mode when it loses
//! power and falls back to its own stored effect.

use crate::engine::layers::Scene;
use crate::k617::effects::HwEffect;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
pub struct LiveState {
    /// the user left a live scene running; only Stop or applying a keyboard effect clears it
    pub on: bool,
    pub scene: Option<Scene>,
    /// firmware effect to give the keyboard back when the scene stops
    pub restore: Option<HwEffect>,
}

impl LiveState {
    /// Something to resume: switched on and a scene with at least one layer.
    pub fn resumable(&self) -> bool {
        self.on && self.scene.as_ref().is_some_and(|s| !s.layers.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::effects::SwEffect;
    use crate::files;

    fn scene() -> Scene {
        Scene::single(SwEffect { kind: "wave".into(), colours: vec![[255, 0, 0]], ..Default::default() })
    }

    #[test]
    fn round_trip_and_missing_file() {
        let path = files::tests::folder("live").join("live.json");
        let hw = HwEffect { id: 0x03, colour: Some([1, 2, 3]), speed: 2, brightness: 4, reverse: true };
        let st = LiveState { on: true, scene: Some(scene()), restore: Some(hw) };
        files::save(&path, &st, false).unwrap();
        assert_eq!(files::load::<LiveState>(&path), st);
        assert!(files::load::<LiveState>(&path).resumable());
    }

    #[test]
    fn corrupt_file_or_empty_scene_resumes_nothing() {
        let path = files::tests::folder("live-bad").join("live.json");
        files::save(&path, &LiveState::default(), false).unwrap();
        std::fs::write(&path, "{ not json").unwrap();
        assert!(!files::load::<LiveState>(&path).resumable());
        let empty = LiveState { on: true, scene: Some(Scene { layers: vec![] }), restore: None };
        assert!(!empty.resumable());
        let off = LiveState { on: false, scene: Some(scene()), restore: None };
        assert!(!off.resumable());
    }
}
