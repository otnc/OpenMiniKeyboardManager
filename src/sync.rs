//! Reading what the keyboard has and working out what to write, shared by the command line and the window.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};

use crate::config::{Layout, Mapping};
use crate::device::Keyboard;
use crate::keymap::Action;
use crate::protocol::{Key, Keyboard884x, MAX_LAYERS, Packet};

/// What each key and knob action of each layer sends, as the keyboard reports it: `None` where nothing is set.
pub type KeyboardState = HashMap<(u8, Key), Option<Action>>;

/// Reads and decodes every key and knob action on `layer` (from 0).
pub fn read_layer(keyboard: &Keyboard, layout: Layout, layer: u8) -> Result<Vec<(Key, Option<Action>)>> {
    let decoder = Keyboard884x::new(layout.keys, layout.knobs)?;
    keyboard
        .read_layer(layout, layer)?
        .iter()
        .map(|record| decoder.decode(record).with_context(|| format!("layer {}", layer + 1)))
        .collect()
}

/// Reads every layer.
pub fn read_all(keyboard: &Keyboard, layout: Layout) -> Result<KeyboardState> {
    let mut state = KeyboardState::new();
    for layer in 0..MAX_LAYERS {
        for (key, action) in read_layer(keyboard, layout, layer)? {
            state.insert((layer, key), action);
        }
    }
    Ok(state)
}

/// The messages that bring the keyboard from `current` to `mapping`, and a line for each change.
pub struct Plan {
    pub packets: Vec<Packet>,
    pub changes: Vec<String>,
    /// Bindings of the mapping that the keyboard already has.
    pub unchanged: usize,
}

/// Works out what to send for `mapping` on a keyboard with `layout`. Bindings the keyboard already has in `current` are left out; with `current` as `None`, everything is written. LED settings are always written, since the keyboard cannot report them.
///
/// ```ignore
/// let plan = sync::plan(&mapping, layout, Some(&sync::read_all(&keyboard, layout)?))?;
/// keyboard.send(&plan.packets)?;
/// ```
pub fn plan(mapping: &Mapping, layout: Layout, current: Option<&KeyboardState>) -> Result<Plan> {
    if let Some(declared) = mapping.layout {
        ensure!(
            declared == layout,
            "the file is for {} keys and {} knobs, but the keyboard has {} keys and {} knobs",
            declared.keys,
            declared.knobs,
            layout.keys,
            layout.knobs
        );
    }
    mapping.check_fits(layout)?;
    let encoder = Keyboard884x::new(layout.keys, layout.knobs)?;
    let mut plan = Plan { packets: Vec::new(), changes: Vec::new(), unchanged: 0 };
    for (layer, key, action) in &mapping.bindings {
        let now = current.and_then(|c| c.get(&(*layer, *key))).and_then(Option::as_ref);
        // A delay is not in what the keyboard reports, so a sequence with one is always written.
        if now == Some(action) && !has_delay(action) {
            plan.unchanged += 1;
            continue;
        }
        plan.changes.push(format!("layer {}, {key}: {action}", layer + 1));
        plan.packets.extend(encoder.bind(*layer, *key, action)?);
    }
    for (layer, mode) in &mapping.leds {
        plan.changes.push(format!("layer {}, led: {mode}", layer + 1));
        plan.packets.extend(Keyboard884x::led(*layer, *mode)?);
    }
    Ok(plan)
}

fn has_delay(action: &Action) -> bool {
    matches!(action, Action::Keys { delay_ms, .. } if *delay_ms != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapping(text: &str) -> Mapping {
        Mapping::parse(text).unwrap()
    }

    const LAYOUT: Layout = Layout { keys: 3, knobs: 1 };

    #[test]
    fn leaves_out_what_the_keyboard_already_has() {
        let m = mapping(r#"{ "layers": [ { "keys": ["A", "B"] }, { "keys": ["C"] } ] }"#);
        let mut current = KeyboardState::new();
        current.insert((0, Key::Button(0)), Some(Action::parse("A").unwrap()));
        current.insert((0, Key::Button(1)), Some(Action::parse("Ctrl+B").unwrap()));
        current.insert((1, Key::Button(0)), None);
        let plan = plan(&m, LAYOUT, Some(&current)).unwrap();
        assert_eq!(plan.changes, ["layer 1, key 2: B", "layer 2, key 1: C"]);
        assert_eq!(plan.unchanged, 1);
        assert_eq!(plan.packets.len(), 2 * 4);
    }

    #[test]
    fn writes_everything_without_a_reading_and_always_writes_delays_and_leds() {
        let m = mapping(r#"{ "layers": [ { "keys": ["A", { "keys": ["B"], "delay": 10 }], "led": "1 red" } ] }"#);
        let mut current = KeyboardState::new();
        current.insert((0, Key::Button(1)), Some(Action::parse("B").unwrap()));
        assert_eq!(plan(&m, LAYOUT, None).unwrap().changes.len(), 3);
        let with_reading = plan(&m, LAYOUT, Some(&current)).unwrap();
        assert_eq!(with_reading.changes, ["layer 1, key 1: A", "layer 1, key 2: B (delay 10 ms)", "layer 1, led: 1 red"]);
    }

    #[test]
    fn refuses_a_file_for_another_layout() {
        let declared = mapping(r#"{ "layout": { "keys": 12, "knobs": 2 }, "layers": [] }"#);
        assert!(plan(&declared, LAYOUT, None).is_err());
        let too_many_keys = mapping(r#"{ "layers": [ { "keys": ["A", "B", "C", "D"] } ] }"#);
        assert!(plan(&too_many_keys, LAYOUT, None).is_err());
    }
}
