//! Small pictures of scenes for the window, drawn by the same code as the real light so they
//! cannot promise something else. Keys, music, screen and load are made up here.

use super::effects::{AudioLevels, Inputs, Rgb, ScreenGrid};
use super::layers::{self, Scene, SceneState};
use crate::layout::Layout;
use crate::sys::Meters;

const TYPED: [&str; 14] = ["E", "A", "Space", "K", "I", "N", "L", "A", "R", "E", "Space", "D", "A", "M"];

fn wobble(x: f32) -> f32 {
    0.5 + 0.3 * (x * 1.7).sin() + 0.2 * (x * 3.1 + 1.0).sin()
}

fn music(t: f32) -> AudioLevels {
    let beat = (1.0 - (t * 2.0).fract() * 1.8).max(0.0);
    let mut a = AudioLevels { bass: 0.25 + 0.75 * beat, ..Default::default() };
    for (b, v) in a.bands.iter_mut().enumerate() {
        let part = b as f32 / 16.0;
        *v = ((0.95 - 0.45 * part) * (0.45 + 0.55 * wobble(t * 2.0 + b as f32 * 1.3)) + beat * (0.35 - part * 0.5).max(0.0)).clamp(0.05, 1.0);
    }
    a.level = a.bands.iter().sum::<f32>() / 16.0 * 1.4;
    a
}

/// An evening sky that drifts slowly.
fn screen(t: f32) -> ScreenGrid {
    let (w, h) = (16, 6);
    let px = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
            let u = (0.5 + 0.5 * ((x * 1.1 + y * 0.5) * 3.0 + t * 0.5).sin()).clamp(0.0, 1.0);
            [250.0 - 200.0 * u, 120.0 - 30.0 * u + 40.0 * y, 60.0 + 150.0 * u]
        })
        .collect();
    ScreenGrid { w, h, px }
}

/// The still picture, then `frames` more at `fps`, each one RGB byte triple per key. The still is
/// the brightest moment of the first seconds, and the movement starts from it.
pub fn draw(scene: &Scene, layout: &Layout, frames: usize, fps: f32) -> Vec<u8> {
    const WARM: f32 = 3.0; // effects that build up (keys typed, rain) have something to show by then
    let look = (2.5 * fps) as usize;
    let (mut st, mut out) = (SceneState::default(), Vec::new());
    let mut all: Vec<Vec<u8>> = Vec::with_capacity(look + frames + 1);
    let warm = (WARM * fps) as usize;
    let mut typed = 0;
    for f in 0..warm + look + frames + 1 {
        let t = f as f32 / fps;
        let mut presses = Vec::new();
        while typed as f32 * 0.42 <= t {
            presses.extend(layout.keys.iter().position(|k| k.ansi == TYPED[typed % TYPED.len()]).map(|i| (i, t)));
            typed += 1;
        }
        let meters = Meters { cpu: 0.45 + 0.12 * (t * 1.5).sin(), gpu: 0.72 + 0.1 * (t * 1.1).sin(), ram: 0.6 + 0.05 * (t * 0.8).sin() };
        let inp = Inputs { presses: &presses, held: &[], audio: &music(t), screen: &screen(t), meters, span: (0.0, 1.0) };
        layers::render(scene, layout, t, &inp, &mut st, &mut out);
        if f >= warm {
            all.push(out.iter().flat_map(|c: &Rgb| c.map(|v| v.clamp(0.0, 255.0) as u8)).collect());
        }
    }
    let light = |f: &Vec<u8>| f.iter().map(|v| *v as u32).sum::<u32>();
    // the first of equals, so a scene that never changes does not jump around
    let still = (0..=look).fold(0, |best, i| if light(&all[i]) > light(&all[best]) + 60 { i } else { best });
    all[still..=still + frames].concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::effects::SwEffect;

    #[test]
    fn every_effect_has_a_picture_that_moves() {
        let layout = crate::layout::load(crate::k617::LAYOUTS_JSON, "tr_iso").unwrap();
        let size = layout.keys.len() * 3;
        for kind in ["wave", "spiral", "aurora", "plasma", "breathe", "stars", "matrix", "fire", "ripple", "trail", "heatmap", "spectrum", "bass", "vu", "ambient", "cpu", "gpu", "ram", "solid"] {
            let px = draw(&Scene::single(SwEffect { kind: kind.into(), ..Default::default() }), &layout, 30, 20.0);
            assert_eq!(px.len(), size * 31, "{kind}");
            let still = &px[..size];
            assert!(still.iter().any(|v| *v > 120), "{kind} is dark");
            if kind != "solid" {
                assert!(px.chunks(size).any(|f| f != still), "{kind} stands still");
            }
        }
    }
    /// For `tests/ui.mjs`: draws the scenes in the file named by PRIZMA_THUMBS (JSON with `layout`,
    /// `scenes` and `frames`) and writes the pixels next to it as `*.px`.
    #[test]
    #[ignore = "helper of the interface tests"]
    fn draw_for_interface_tests() {
        #[derive(serde::Deserialize)]
        struct Ask {
            layout: String,
            scenes: Vec<Scene>,
            frames: usize,
        }
        let path = std::path::PathBuf::from(std::env::var("PRIZMA_THUMBS").unwrap());
        let ask: Ask = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let layout = crate::layout::load(crate::k617::LAYOUTS_JSON, &ask.layout).unwrap();
        let px: Vec<u8> = ask.scenes.iter().flat_map(|s| draw(s, &layout, ask.frames, 20.0)).collect();
        std::fs::write(path.with_extension("px"), px).unwrap();
    }
}
