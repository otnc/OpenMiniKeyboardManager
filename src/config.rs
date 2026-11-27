// Copyright (C) 2026 otoneko.
// SPDX-License-Identifier: MIT

//! The mapping file: which key sends what, on each layer.
//!
//! ```json
//! {
//!   "layout": { "keys": 6, "knobs": 1 },
//!   "layers": [
//!     {
//!       "keys": ["F13", "F14", null, "Ctrl+C", ["Ctrl+A", "Ctrl+C"], "MediaPlayPause"],
//!       "knobs": [{ "ccw": "VolumeDown", "press": "VolumeMute", "cw": "VolumeUp" }],
//!       "led": "1 blue"
//!     }
//!   ]
//! }
//! ```
//!
//! A key is a combination, a list of combinations typed in order, or `{ "keys": [...], "delay": 100 }` for a list with a pause in milliseconds between items. `null` leaves the key as it is on the keyboard. `layout` may be left out, since the keyboard reports its numbers of keys and knobs; when it is given, uploading checks it against the keyboard.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::keymap::Action;
use crate::protocol::{Key, KnobAction, LedMode, MAX_LAYERS};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MappingFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
    pub layers: Vec<LayerFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub keys: u8,
    #[serde(default)]
    pub knobs: u8,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LayerFile {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<Option<Binding>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub knobs: Vec<KnobFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub led: Option<String>,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KnobFile {
    pub ccw: Option<Binding>,
    pub press: Option<Binding>,
    pub cw: Option<Binding>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Binding {
    One(String),
    Sequence(Vec<String>),
    Delayed { keys: Vec<String>, delay: u16 },
}

impl Binding {
    fn to_action(&self) -> Result<Action> {
        match self {
            Binding::One(s) => Action::parse(s),
            Binding::Sequence(items) => Action::parse_sequence(items, 0),
            Binding::Delayed { keys, delay } => Action::parse_sequence(keys, *delay),
        }
    }

    fn from_action(action: &Action) -> Self {
        match action {
            Action::Keys { chords, delay_ms: 0 } if chords.len() == 1 => Binding::One(chords[0].to_string()),
            Action::Keys { chords, delay_ms: 0 } => Binding::Sequence(chords.iter().map(ToString::to_string).collect()),
            Action::Keys { chords, delay_ms } => Binding::Delayed {
                keys: chords.iter().map(ToString::to_string).collect(),
                delay: *delay_ms,
            },
            Action::Media(_) | Action::Mouse { .. } => Binding::One(action.to_string()),
        }
    }
}

/// The mapping file read and checked: what to send to each key, and the LED mode of each layer.
#[derive(Debug)]
pub struct Mapping {
    pub layout: Option<Layout>,
    pub bindings: Vec<(u8, Key, Action)>,
    pub leds: Vec<(u8, LedMode)>,
}

impl Mapping {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("in {}", path.display()))
    }

    /// Reads and checks the JSON text of a mapping file. Every error names the layer and key it is about. Keys and knobs beyond `layout` are refused only when the file gives one; see [`Mapping::check_fits`].
    pub fn parse(text: &str) -> Result<Self> {
        let file: MappingFile = serde_json::from_str(text)?;
        ensure!(file.layers.len() <= MAX_LAYERS as usize, "there are at most {MAX_LAYERS} layers");

        let mut bindings = Vec::new();
        let mut leds = Vec::new();
        for (layer, layer_file) in (0u8..).zip(&file.layers) {
            let at = |key: Key| format!("layer {}, {key}", layer + 1);
            for (n, binding) in (0u8..).zip(&layer_file.keys) {
                if let Some(binding) = binding {
                    let key = Key::Button(n);
                    bindings.push((layer, key, binding.to_action().with_context(|| at(key))?));
                }
            }
            for (n, knob) in (0u8..).zip(&layer_file.knobs) {
                let actions = [
                    (KnobAction::RotateCcw, &knob.ccw),
                    (KnobAction::Press, &knob.press),
                    (KnobAction::RotateCw, &knob.cw),
                ];
                for (action, binding) in actions {
                    if let Some(binding) = binding {
                        let key = Key::Knob(n, action);
                        bindings.push((layer, key, binding.to_action().with_context(|| at(key))?));
                    }
                }
            }
            if let Some(led) = &layer_file.led {
                leds.push((layer, LedMode::parse(led).with_context(|| format!("layer {}, led", layer + 1))?));
            }
        }
        let mapping = Self {
            layout: file.layout,
            bindings,
            leds,
        };
        if let Some(layout) = mapping.layout {
            mapping.check_fits(layout)?;
        }
        Ok(mapping)
    }

    /// Fails if the file binds a key or knob that `layout` does not have.
    pub fn check_fits(&self, layout: Layout) -> Result<()> {
        for (layer, key, _) in &self.bindings {
            let fits = match *key {
                Key::Button(n) => n < layout.keys,
                Key::Knob(n, _) => n < layout.knobs,
            };
            ensure!(
                fits,
                "layer {}, {key}: the keyboard has {} keys and {} knobs",
                layer + 1,
                layout.keys,
                layout.knobs
            );
        }
        Ok(())
    }
}

/// Builds a mapping file from what the keyboard reports: `layers` holds, for each layer, every key and knob action with what it sends, `None` for nothing set.
pub fn file_from_keyboard(layout: Layout, layers: &[Vec<(Key, Option<Action>)>]) -> MappingFile {
    let layers = layers
        .iter()
        .map(|bindings| {
            let mut layer = LayerFile {
                keys: (0..layout.keys).map(|_| None).collect(),
                knobs: (0..layout.knobs).map(|_| KnobFile::default()).collect(),
                led: None,
            };
            for (key, action) in bindings {
                let binding = action.as_ref().map(Binding::from_action);
                match *key {
                    Key::Button(n) => layer.keys[n as usize] = binding,
                    Key::Knob(n, KnobAction::RotateCcw) => layer.knobs[n as usize].ccw = binding,
                    Key::Knob(n, KnobAction::Press) => layer.knobs[n as usize].press = binding,
                    Key::Knob(n, KnobAction::RotateCw) => layer.knobs[n as usize].cw = binding,
                }
            }
            layer
        })
        .collect();
    MappingFile { layout: Some(layout), layers }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"{
        "layout": { "keys": 6, "knobs": 1 },
        "layers": [
            {
                "keys": ["F13", null, ["Ctrl+A", "Ctrl+C"], { "keys": ["A", "B"], "delay": 100 }],
                "knobs": [{ "ccw": "VolumeDown", "cw": "VolumeUp" }],
                "led": "1 blue"
            },
            { "keys": ["F14"] }
        ]
    }"#;

    fn written(mapping: &Mapping) -> Vec<String> {
        mapping
            .bindings
            .iter()
            .map(|(layer, key, action)| format!("{} {key}: {action}", layer + 1))
            .collect()
    }

    #[test]
    fn reads_bindings_in_order_and_skips_null() {
        let mapping = Mapping::parse(EXAMPLE).unwrap();
        assert_eq!(
            written(&mapping),
            [
                "1 key 1: F13",
                "1 key 3: Ctrl+A, Ctrl+C",
                "1 key 4: A, B (delay 100 ms)",
                "1 knob 1 ccw: VolumeDown",
                "1 knob 1 cw: VolumeUp",
                "2 key 1: F14",
            ]
        );
        assert_eq!(mapping.leds.len(), 1);
    }

    #[test]
    fn errors_name_the_layer_and_key() {
        let text = r#"{ "layers": [ {}, { "keys": ["A", "Ctrl+Nope"] } ] }"#;
        let err = format!("{:#}", Mapping::parse(text).unwrap_err());
        assert!(err.starts_with("layer 2, key 2: "), "{err}");
    }

    #[test]
    fn layout_is_optional_and_checked_when_given() {
        let three_keys = r#"{ "layers": [ { "keys": ["A", "B", "C"], "knobs": [{ "press": "A" }] } ] }"#;
        let mapping = Mapping::parse(three_keys).unwrap();
        assert!(mapping.check_fits(Layout { keys: 3, knobs: 1 }).is_ok());
        assert!(mapping.check_fits(Layout { keys: 2, knobs: 1 }).is_err());
        assert!(mapping.check_fits(Layout { keys: 3, knobs: 0 }).is_err());

        let declared_too_small = r#"{ "layout": { "keys": 2 }, "layers": [ { "keys": ["A", "B", "C"] } ] }"#;
        assert!(Mapping::parse(declared_too_small).is_err());
    }

    #[test]
    fn rejects_malformed_files() {
        let too_many_layers = r#"{ "layers": [ {}, {}, {}, {} ] }"#;
        let unknown_field = r#"{ "layers": [ { "key": [] } ] }"#;
        let old_layout = r#"{ "layout": { "rows": 1, "cols": 1 }, "layers": [] }"#;
        for text in [too_many_layers, unknown_field, old_layout] {
            assert!(Mapping::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_file_built_from_the_keyboard_reads_back_the_same() {
        let layout = Layout { keys: 4, knobs: 1 };
        let layers = vec![
            vec![
                (Key::Button(0), Some(Action::parse("Ctrl+Shift+Q").unwrap())),
                (Key::Button(1), None),
                (Key::Button(2), Some(Action::parse_sequence(&["Ctrl+A", "B"], 0).unwrap())),
                (Key::Button(3), Some(Action::parse("Consumer070").unwrap())),
                (Key::Knob(0, KnobAction::Press), Some(Action::parse("Alt+MouseMiddle").unwrap())),
            ],
            vec![(Key::Knob(0, KnobAction::RotateCw), Some(Action::parse("Ctrl").unwrap()))],
        ];
        let text = serde_json::to_string_pretty(&file_from_keyboard(layout, &layers)).unwrap();
        let mapping = Mapping::parse(&text).unwrap();
        assert_eq!(mapping.layout, Some(layout));
        let expected: Vec<_> = layers
            .iter()
            .zip(0u8..)
            .flat_map(|(bindings, layer)| {
                bindings
                    .iter()
                    .filter_map(move |(key, action)| action.as_ref().map(|a| (layer, *key, a.clone())))
            })
            .collect();
        let mut actual = mapping.bindings.clone();
        let order = |(layer, key, _): &(u8, Key, Action)| (*layer, key.to_string());
        actual.sort_by_key(order);
        let mut expected = expected;
        expected.sort_by_key(order);
        assert_eq!(actual, expected);
    }
}
