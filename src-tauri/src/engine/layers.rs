//! Layered scenes: several software effects stacked bottom to top, each limited to a set of keys.

use super::effects::{self, Inputs, Rgb, State, SwEffect};
use crate::layout::Layout;
use serde::{Deserialize, Serialize};

fn one() -> f32 {
    1.0
}

fn yes() -> bool {
    true
}

/// How a layer combines with what is below it.
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Blend {
    /// covers what is below (by opacity)
    #[default]
    Normal,
    /// adds its light on top: dark parts leave the layer below untouched
    Add,
    /// keeps whichever is brighter, per channel
    Max,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub struct Layer {
    pub effect: SwEffect,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default)]
    pub blend: Blend,
    /// key ids (`Key::ansi`) the layer covers; empty = the whole keyboard. Ids, not indices, so a
    /// scene survives switching between the TR and ANSI layouts.
    #[serde(default)]
    pub keys: Vec<String>,
    #[serde(default = "yes")]
    pub visible: bool,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Default)]
pub struct Scene {
    /// bottom first
    #[serde(default)]
    pub layers: Vec<Layer>,
}

impl Scene {
    #[cfg(test)]
    pub fn single(effect: SwEffect) -> Self {
        Scene { layers: vec![Layer { effect, opacity: 1.0, blend: Blend::Normal, keys: Vec::new(), visible: true }] }
    }

    /// Effect kinds of the visible layers (decides which inputs must run).
    pub fn kinds(&self) -> impl Iterator<Item = &str> {
        self.layers.iter().filter(|l| l.visible).map(|l| l.effect.kind.as_str())
    }

    /// Same stack of effects, perhaps with other settings: an edit, not another scene.
    pub fn same_stack(&self, other: &Scene) -> bool {
        self.kinds().eq(other.kinds())
    }
}

/// Per-layer effect state, kept across frames. Indexed like `Scene::layers`.
#[derive(Default)]
pub struct SceneState {
    layers: Vec<(State, Vec<Rgb>)>,
}

impl SceneState {
    /// The clock starts at zero again.
    pub fn rewind(&mut self) {
        for (s, _) in &mut self.layers {
            s.rewind();
        }
    }
}

/// Render every visible layer and blend them, bottom to top, into `out` (one colour per key).
pub fn render(scene: &Scene, layout: &Layout, t: f32, inp: &Inputs, st: &mut SceneState, out: &mut Vec<Rgb>) {
    let n = layout.keys.len();
    out.clear();
    out.resize(n, [0.0; 3]);
    st.layers.resize_with(scene.layers.len(), Default::default);
    for (layer, (ls, buf)) in scene.layers.iter().zip(st.layers.iter_mut()) {
        if !layer.visible || layer.opacity <= 0.0 {
            continue;
        }
        let covers = |ansi: &str| (layer.keys.is_empty() || layer.keys.iter().any(|k| k == ansi)) && layer.effect.lights(ansi);
        let span = layout.keys.iter().filter(|k| covers(&k.ansi)).fold((1.0f32, 0.0f32), |s, k| (s.0.min(k.cx), s.1.max(k.cx)));
        effects::render(&layer.effect, layout, t, &Inputs { span, ..*inp }, ls, buf);
        let a = layer.opacity.clamp(0.0, 1.0);
        for (i, key) in layout.keys.iter().enumerate() {
            if !covers(&key.ansi) {
                continue;
            }
            let (below, top) = (out[i], buf[i]);
            out[i] = match layer.blend {
                Blend::Normal => [0, 1, 2].map(|c| below[c] + (top[c] - below[c]) * a),
                Blend::Add => [0, 1, 2].map(|c| (below[c] + top[c] * a).min(255.0)),
                Blend::Max => [0, 1, 2].map(|c| below[c].max(top[c] * a)),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::effects::{AudioLevels, ScreenGrid};

    fn solid(rgb: [u8; 3]) -> SwEffect {
        SwEffect { colours: vec![rgb], ..Default::default() }
    }

    fn run(scene: &Scene) -> (Layout, Vec<Rgb>) {
        let layout = crate::layout::load(crate::k617::LAYOUTS_JSON, "tr_iso").unwrap();
        let (audio, screen) = (AudioLevels::default(), ScreenGrid::default());
        let inp = Inputs { presses: &[], held: &[], audio: &audio, screen: &screen, meters: Default::default(), span: (0.0, 1.0) };
        let mut out = Vec::new();
        render(scene, &layout, 0.5, &inp, &mut SceneState::default(), &mut out);
        (layout, out)
    }

    fn at(layout: &Layout, out: &[Rgb], id: &str) -> [u8; 3] {
        let i = layout.keys.iter().position(|k| k.ansi == id).unwrap();
        out[i].map(|v| v.round() as u8)
    }

    #[test]
    fn masked_layer_only_touches_its_keys() {
        let mut scene = Scene::single(solid([0, 0, 255]));
        scene.layers.push(Layer { keys: vec!["W".into(), "A".into(), "S".into(), "D".into()], ..Scene::single(solid([255, 0, 0])).layers[0].clone() });
        let (layout, out) = run(&scene);
        assert_eq!(at(&layout, &out, "W"), [255, 0, 0]);
        assert_eq!(at(&layout, &out, "D"), [255, 0, 0]);
        assert_eq!(at(&layout, &out, "Q"), [0, 0, 255]);
    }

    #[test]
    fn blend_modes() {
        let mut scene = Scene::single(solid([100, 0, 0]));
        let top = |blend, opacity| Layer { blend, opacity, ..Scene::single(solid([0, 200, 0])).layers[0].clone() };
        scene.layers.push(top(Blend::Normal, 0.5));
        let (l, out) = run(&scene);
        assert_eq!(at(&l, &out, "Q"), [50, 100, 0]);
        scene.layers[1] = top(Blend::Add, 1.0);
        let (l, out) = run(&scene);
        assert_eq!(at(&l, &out, "Q"), [100, 200, 0]);
        scene.layers[1] = top(Blend::Max, 0.25);
        let (l, out) = run(&scene);
        assert_eq!(at(&l, &out, "Q"), [100, 50, 0]);
    }

    #[test]
    fn unpainted_keys_show_the_layer_below() {
        let mut scene = Scene::single(solid([0, 0, 255]));
        let paint = SwEffect { kind: "paint".into(), paint: [("Q".to_string(), [255, 0, 0]), ("W".to_string(), [0, 255, 0])].into(), ..Default::default() };
        scene.layers.push(Scene::single(paint).layers.remove(0));
        let (l, out) = run(&scene);
        assert_eq!(at(&l, &out, "Q"), [255, 0, 0]);
        assert_eq!(at(&l, &out, "W"), [0, 255, 0]);
        assert_eq!(at(&l, &out, "E"), [0, 0, 255]);
        // files written before painting existed, and scenes without it, stay as they were
        let old: SwEffect = serde_json::from_str(r#"{"kind":"wave","colours":[[1,2,3]]}"#).unwrap();
        assert!(old.paint.is_empty() && !serde_json::to_string(&old).unwrap().contains("paint"));
    }

    #[test]
    fn hidden_layers_are_skipped() {
        let mut scene = Scene::single(solid([10, 20, 30]));
        scene.layers.push(Layer { visible: false, ..Scene::single(solid([255, 255, 255])).layers[0].clone() });
        let (l, out) = run(&scene);
        assert_eq!(at(&l, &out, "Space"), [10, 20, 30]);
    }
}
