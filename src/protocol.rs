// Copyright (C) 2026 otoneko.
// SPDX-License-Identifier: MIT

//! The messages that program keyboards with product IDs 0x8840, 0x8842 and 0x8850.
//!
//! Ported from ch57x-keyboard-tool by Mikhail Trishchenkov (MIT License); see THIRD_PARTY_NOTICES.md.

use std::fmt;

use anyhow::{Result, bail, ensure};

use crate::keymap::{Action, Chord, MouseAction};

pub const PACKET_LEN: usize = 64;

/// One message to the keyboard. The first byte, 0x03, is also the HID report ID of the configuration interface.
pub type Packet = [u8; PACKET_LEN];

/// Asks for the number of keys and knobs. The vendor's software sends it each time a keyboard is plugged in.
pub const LAYOUT_QUERY: Packet = {
    let mut p = [0; PACKET_LEN];
    (p[0], p[1], p[2], p[3]) = (0x03, 0xFB, 0xFB, 0xFB);
    p
};

pub const MAX_LAYERS: u8 = 3;
const MAX_BUTTONS: u8 = 15;
const MAX_CHORDS: usize = 18;
const MAX_DELAY_MS: u16 = 6000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KnobAction {
    RotateCcw = 0,
    Press = 1,
    RotateCw = 2,
}

/// A key or knob action, numbered from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Button(u8),
    Knob(u8, KnobAction),
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Key::Button(n) => write!(f, "key {}", n + 1),
            Key::Knob(n, KnobAction::RotateCcw) => write!(f, "knob {} ccw", n + 1),
            Key::Knob(n, KnobAction::Press) => write!(f, "knob {} press", n + 1),
            Key::Knob(n, KnobAction::RotateCw) => write!(f, "knob {} cw", n + 1),
        }
    }
}

/// The LED colors by number. Colors 1 to 7 are those of the vendor's software; 0 is no valid color, which the author's 0x8840 shows as white.
pub const LED_COLORS: [&str; 8] = ["white", "red", "orange", "yellow", "green", "cyan", "blue", "purple"];

/// An LED setting: a mode from 0 to 5 and a color from [`LED_COLORS`]. On the author's 0x8840, mode 0 is off, 1 always lit, 2 and 3 light the keys one after another from the top right or the bottom when a key is pressed, 4 lights the top right key when a key is pressed, and 5 is white whatever the color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedMode {
    pub mode: u8,
    pub color: u8,
}

impl LedMode {
    pub const MAX_MODE: u8 = 5;

    /// Reads "<mode> <color>", such as "1 blue": a mode from 0 to 5 and a color named as in [`LED_COLORS`] or numbered 0 to 7.
    pub fn parse(s: &str) -> Result<Self> {
        let words: Vec<_> = s.split_whitespace().collect();
        let [mode, color] = words.as_slice() else {
            bail!("write the LED setting as \"<mode> <color>\", such as \"1 blue\"")
        };
        let mode: u8 = mode
            .parse()
            .ok()
            .filter(|m| *m <= Self::MAX_MODE)
            .ok_or_else(|| anyhow::anyhow!("LED mode {mode:?} is not 0 to {}", Self::MAX_MODE))?;
        let color = match LED_COLORS.iter().position(|c| c.eq_ignore_ascii_case(color)) {
            Some(i) => i as u8,
            None => color
                .parse()
                .ok()
                .filter(|c| (*c as usize) < LED_COLORS.len())
                .ok_or_else(|| anyhow::anyhow!("unknown LED color {color:?}"))?,
        };
        Ok(Self { mode, color })
    }

    fn code(self) -> u8 {
        // Code 00 lights the keys white instead of turning them off, so "off" always carries a valid color.
        let color = if self.mode == 0 && self.color == 0 { 1 } else { self.color };
        (color << 4) | self.mode
    }
}

impl fmt::Display for LedMode {
    /// Writes the setting as [`LedMode::parse`] reads it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.mode, LED_COLORS[self.color as usize])
    }
}

/// A keyboard of the 0x884x family with a given number of keys and knobs.
#[derive(Debug, Clone, Copy)]
pub struct Keyboard884x {
    buttons: u8,
    knobs: u8,
}

impl Keyboard884x {
    /// Fails for a layout no known model has: at most 15 keys with 3 knobs, or 12 keys with 4 knobs.
    pub fn new(buttons: u8, knobs: u8) -> Result<Self> {
        ensure!(
            (buttons <= MAX_BUTTONS && knobs <= 3) || (buttons <= 12 && knobs <= 4),
            "unsupported layout: {buttons} keys and {knobs} knobs"
        );
        Ok(Self { buttons, knobs })
    }

    /// The messages that make `key` on `layer` (from 0) send `action`. Each binding ends with the messages that make the keyboard store it.
    ///
    /// ```ignore
    /// let kb = Keyboard884x::new(6, 1)?;
    /// let packets = kb.bind(0, Key::Button(0), &Action::parse("F13")?)?;
    /// ```
    pub fn bind(&self, layer: u8, key: Key, action: &Action) -> Result<Vec<Packet>> {
        ensure!(layer < MAX_LAYERS, "layer {} does not exist; there are {MAX_LAYERS}", layer + 1);
        let key_id = self.key_id(key)?;
        let mut msg = vec![0x03, 0xFE, key_id, layer + 1, action_kind(action), 0, 0, 0, 0, 0];
        match action {
            Action::Keys { chords, .. } => {
                ensure!(chords.len() <= MAX_CHORDS, "{key}: a key sequence takes at most {MAX_CHORDS} keys");
                // A single chord of modifiers only is sent with count 0, which keeps it held so it combines with other keys.
                let count = if chords.len() == 1 && chords[0].usage == 0 { 0 } else { chords.len() as u8 };
                msg.push(count);
                for chord in chords {
                    msg.extend([chord.modifiers, chord.usage]);
                }
            }
            Action::Media(usage) => {
                let [low, high] = usage.to_le_bytes();
                msg.extend([0, low, high]);
            }
            Action::Mouse {
                action: MouseAction::Click(buttons),
                modifiers,
            } => {
                msg.extend([0x01, *modifiers, *buttons]);
            }
            Action::Mouse {
                action: MouseAction::Wheel(delta),
                modifiers,
            } => {
                msg.extend([0x03, *modifiers, 0, 0, 0, *delta as u8]);
            }
        }

        let mut packets = vec![packet(&msg)];
        if let Action::Keys { delay_ms, .. } = action
            && *delay_ms != 0
        {
            ensure!(*delay_ms <= MAX_DELAY_MS, "{key}: the delay is at most {MAX_DELAY_MS} ms");
            let [low, high] = delay_ms.to_le_bytes();
            packets.push(packet(&[0x03, 0xFE, key_id, layer + 1, 0x05, low, high]));
        }
        packets.extend([packet(&[0x03, 0xAA, 0xAA]), packet(&[0x03, 0xFD, 0xFE, 0xFF]), packet(&[0x03, 0xAA, 0xAA])]);
        Ok(packets)
    }

    /// The messages that set the LEDs of `layer` (from 0). The setting is stored like a key binding of kind 8 on key 0xB0, as the vendor's software writes it.
    ///
    /// ch57x-keyboard-tool sends the code three bytes earlier (`03 FE B0 <layer> 08 00 05 01 00 <code> 00 34`). On the author's 0x8840 that lit the keys white whatever the color, so its layout is not used.
    pub fn led(layer: u8, mode: LedMode) -> Result<Vec<Packet>> {
        ensure!(layer < MAX_LAYERS, "layer {} does not exist; there are {MAX_LAYERS}", layer + 1);
        Ok(vec![led_record(layer, mode.code(), &[]), packet(&[0x03, 0xFD, 0xFE, 0xFF])])
    }

    /// Reads one record of the answer to [`read_layer`]: which key it is about and what that key sends, or `None` for a key with nothing set. A pause between the keys of a sequence is not in the record, so the action always has a delay of 0.
    pub fn decode(&self, record: &[u8]) -> Result<(Key, Option<Action>)> {
        let mut r = [0u8; PACKET_LEN];
        let len = record.len().min(PACKET_LEN);
        r[..len].copy_from_slice(&record[..len]);
        ensure!(r[0] == 0x03 && r[1] == 0xFA, "not a key record: {:02x?}", trimmed_slice(&r));
        let key = self.key_from_id(r[2])?;
        // Bytes past what the kind uses can hold leftovers of a longer binding written earlier, so they are ignored.
        let action = match r[4] {
            0 => None,
            1 => match r[10] {
                0 if r[11] == 0 => None,
                0 => Some(Action::Keys {
                    chords: vec![Chord { modifiers: r[11], usage: 0 }],
                    delay_ms: 0,
                }),
                count => {
                    ensure!(count as usize <= MAX_CHORDS, "{key}: {count} keys in a sequence");
                    let chords = (0..count as usize)
                        .map(|i| Chord {
                            modifiers: r[11 + 2 * i],
                            usage: r[12 + 2 * i],
                        })
                        .collect();
                    Some(Action::Keys { chords, delay_ms: 0 })
                }
            },
            2 => match u16::from_le_bytes([r[11], r[12]]) {
                0 => None,
                usage => Some(Action::Media(usage)),
            },
            3 => match r[10] {
                0x01 => Some(Action::Mouse {
                    action: MouseAction::Click(r[12]),
                    modifiers: r[11],
                }),
                0x03 => Some(Action::Mouse {
                    action: MouseAction::Wheel(r[15] as i8),
                    modifiers: r[11],
                }),
                other => bail!("{key}: mouse action {other:#04x} (moving or dragging) is not supported"),
            },
            kind => bail!("{key}: unknown kind {kind}: {:02x?}", trimmed_slice(&r)),
        };
        Ok((key, action))
    }

    fn key_from_id(&self, id: u8) -> Result<Key> {
        let knob_action = |n: u8| [KnobAction::RotateCcw, KnobAction::Press, KnobAction::RotateCw][n as usize];
        let key = match id {
            13..=15 if self.knobs == 4 => Key::Knob(3, knob_action(id - 13)),
            1..=MAX_BUTTONS => Key::Button(id - 1),
            16..=24 => Key::Knob((id - 16) / 3, knob_action((id - 16) % 3)),
            _ => bail!("unknown key number {id}"),
        };
        self.key_id(key)?;
        Ok(key)
    }

    fn key_id(&self, key: Key) -> Result<u8> {
        match key {
            Key::Button(n) if n >= self.buttons => bail!("{key} does not exist; there are {} keys", self.buttons),
            Key::Button(n) => Ok(n + 1),
            Key::Knob(n, _) if n >= self.knobs => bail!("{key} does not exist; there are {} knobs", self.knobs),
            // On models with 12 keys and 4 knobs the fourth knob takes the IDs of keys 13 to 15, not 25 to 27.
            Key::Knob(3, action) => Ok(13 + action as u8),
            Key::Knob(n, action) => Ok(MAX_BUTTONS + 1 + 3 * n + action as u8),
        }
    }
}

fn action_kind(action: &Action) -> u8 {
    match action {
        Action::Keys { .. } => 1,
        Action::Media(_) => 2,
        Action::Mouse { .. } => 3,
    }
}

fn packet(msg: &[u8]) -> Packet {
    let mut p = [0; PACKET_LEN];
    p[..msg.len()].copy_from_slice(msg);
    p
}

/// The LED record of `layer` (from 0) with `code` in the vendor's place for it, and `extra` bytes set at the given indexes, for experiments with bytes the vendor leaves at 0.
pub fn led_record(layer: u8, code: u8, extra: &[(usize, u8)]) -> Packet {
    let mut p = packet(&[0x03, 0xFE, 0xB0, layer + 1, 0x08, 0, 0, 0, 0, 0, 0x01, 0x00, code]);
    for &(index, value) in extra {
        p[index] = value;
    }
    p
}

/// Asks for what the keys of `layer` (from 1) are set to. The keyboard answers with one input report per key, then three per knob.
pub fn read_layer(keys: u8, knobs: u8, layer: u8) -> Packet {
    packet(&[0x03, 0xFA, keys, knobs, layer])
}

/// Reads a packet written in hexadecimal, spaces allowed. Refuses the commands that the vendor's software uses to update the firmware (0xEF) and to change the model the keyboard reports (0xFC), since a wrong one could leave the keyboard unusable.
pub fn parse_raw(s: &str) -> Result<Packet> {
    let hex: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    ensure!(
        hex.len().is_multiple_of(2) && hex.len() <= 2 * PACKET_LEN,
        "{s:?} is not up to {PACKET_LEN} bytes of hexadecimal"
    );
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| anyhow::anyhow!("{s:?}: {e}"))?;
    ensure!(bytes.first() == Some(&0x03), "{s:?}: a packet starts with report ID 03");
    ensure!(!matches!(bytes.get(1), Some(0xEF | 0xFC)), "{s:?}: this command is refused");
    Ok(packet(&bytes))
}

/// The bytes of a packet up to its last non-zero byte, for logs and dry runs.
pub fn trimmed(p: &Packet) -> &[u8] {
    trimmed_slice(p)
}

pub fn trimmed_slice(p: &[u8]) -> &[u8] {
    let end = p.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    &p[..end]
}

/// The expected bytes in these tests are those of the tests in ch57x-keyboard-tool 1.7.0, which were checked against real keyboards.
#[cfg(test)]
mod tests {
    use super::*;

    const STORE: [&[u8]; 3] = [&[0x03, 0xAA, 0xAA], &[0x03, 0xFD, 0xFE, 0xFF], &[0x03, 0xAA, 0xAA]];

    #[track_caller]
    fn assert_packets(actual: &[Packet], expected: &[&[u8]]) {
        let actual: Vec<_> = actual.iter().map(trimmed).collect();
        assert_eq!(actual, expected);
    }

    fn with_store<'a>(first: &[&'a [u8]]) -> Vec<&'a [u8]> {
        first.iter().copied().chain(STORE).collect()
    }

    fn bind(key: Key, action: &str) -> Vec<Packet> {
        Keyboard884x::new(12, 3).unwrap().bind(0, key, &Action::parse(action).unwrap()).unwrap()
    }

    #[test]
    fn key_combination() {
        assert_packets(
            &bind(Key::Button(0), "Ctrl+A"),
            &with_store(&[&[0x03, 0xFE, 0x01, 0x01, 0x01, 0, 0, 0, 0, 0, 0x01, 0x01, 0x04]]),
        );
    }

    #[test]
    fn media_key() {
        assert_packets(
            &bind(Key::Button(1), "VolumeUp"),
            &with_store(&[&[0x03, 0xFE, 0x02, 0x01, 0x02, 0, 0, 0, 0, 0, 0, 0xE9]]),
        );
    }

    #[test]
    fn mouse_click() {
        assert_packets(
            &bind(Key::Button(2), "MouseLeft"),
            &with_store(&[&[0x03, 0xFE, 0x03, 0x01, 0x03, 0, 0, 0, 0, 0, 0x01, 0x00, 0x01]]),
        );
    }

    #[test]
    fn mouse_wheel() {
        let up = Action::Mouse {
            action: MouseAction::Wheel(3),
            modifiers: 0,
        };
        let packets = Keyboard884x::new(12, 3).unwrap().bind(0, Key::Button(4), &up).unwrap();
        assert_packets(
            &packets,
            &with_store(&[&[0x03, 0xFE, 0x05, 0x01, 0x03, 0, 0, 0, 0, 0, 0x03, 0x00, 0, 0, 0, 0x03]]),
        );
    }

    #[test]
    fn delay_adds_a_message_before_storing() {
        let action = Action::parse_sequence(&["Ctrl+A"], 1000).unwrap();
        let packets = Keyboard884x::new(12, 3).unwrap().bind(0, Key::Button(0), &action).unwrap();
        assert_packets(
            &packets,
            &with_store(&[
                &[0x03, 0xFE, 0x01, 0x01, 0x01, 0, 0, 0, 0, 0, 0x01, 0x01, 0x04],
                &[0x03, 0xFE, 0x01, 0x01, 0x05, 0xE8, 0x03],
            ]),
        );
    }

    #[test]
    fn delay_limit() {
        let kb = Keyboard884x::new(12, 3).unwrap();
        assert!(kb.bind(0, Key::Button(0), &Action::parse_sequence(&["A"], 6000).unwrap()).is_ok());
        assert!(kb.bind(0, Key::Button(0), &Action::parse_sequence(&["A"], 6001).unwrap()).is_err());
    }

    #[test]
    fn modifier_alone_is_sent_with_count_zero() {
        assert_packets(
            &bind(Key::Button(0), "Ctrl"),
            &with_store(&[&[0x03, 0xFE, 0x01, 0x01, 0x01, 0, 0, 0, 0, 0, 0x00, 0x01]]),
        );
    }

    #[test]
    fn sequence_length_limit() {
        let kb = Keyboard884x::new(12, 3).unwrap();
        let ok: Vec<_> = (0..18).map(|_| "A").collect();
        let too_long: Vec<_> = (0..19).map(|_| "A").collect();
        assert!(kb.bind(0, Key::Button(0), &Action::parse_sequence(&ok, 0).unwrap()).is_ok());
        assert!(kb.bind(0, Key::Button(0), &Action::parse_sequence(&too_long, 0).unwrap()).is_err());
    }

    #[test]
    fn key_ids() {
        let kb = Keyboard884x::new(15, 3).unwrap();
        assert_eq!(kb.key_id(Key::Button(0)).unwrap(), 1);
        assert_eq!(kb.key_id(Key::Button(14)).unwrap(), 15);
        assert_eq!(kb.key_id(Key::Knob(0, KnobAction::RotateCcw)).unwrap(), 16);
        assert_eq!(kb.key_id(Key::Knob(0, KnobAction::Press)).unwrap(), 17);
        assert_eq!(kb.key_id(Key::Knob(2, KnobAction::RotateCw)).unwrap(), 24);
        assert!(kb.key_id(Key::Knob(3, KnobAction::Press)).is_err());
    }

    #[test]
    fn fourth_knob_takes_ids_of_keys_13_to_15() {
        let kb = Keyboard884x::new(12, 4).unwrap();
        assert_eq!(kb.key_id(Key::Knob(3, KnobAction::Press)).unwrap(), 0x0E);
        assert!(kb.key_id(Key::Button(12)).is_err());
        assert!(Keyboard884x::new(15, 4).is_err());
    }

    #[test]
    fn keys_outside_the_layout_are_rejected() {
        let kb = Keyboard884x::new(6, 1).unwrap();
        assert!(kb.key_id(Key::Button(5)).is_ok());
        assert!(kb.key_id(Key::Button(6)).is_err());
        assert!(kb.key_id(Key::Knob(1, KnobAction::Press)).is_err());
        assert!(kb.bind(3, Key::Button(0), &Action::parse("A").unwrap()).is_err());
    }

    #[test]
    fn led_codes_put_color_in_the_high_nibble() {
        let cases = [
            ("1 red", 0x11),
            ("1 blue", 0x61),
            ("0 7", 0x70),
            ("5 purple", 0x75),
            ("4 Cyan", 0x54),
            ("1 white", 0x01),
            ("0 white", 0x10),
            ("0 0", 0x10),
        ];
        for (input, code) in cases {
            let led = LedMode::parse(input).unwrap();
            assert_eq!(led.code(), code, "{input}");
            assert_eq!(LedMode::parse(&led.to_string()).unwrap(), led, "{input}");
        }
        for input in ["6 red", "1 black", "1 8", "1", "backlight blue", "1 blue extra"] {
            assert!(LedMode::parse(input).is_err(), "{input}");
        }
    }

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }

    /// Records read from the author's 0x8840 (12 keys, 2 knobs) on 2026-11-27, with what the vendor's software had set.
    #[test]
    fn decodes_records_read_from_a_real_keyboard() {
        let kb = Keyboard884x::new(12, 2).unwrap();
        let cases = [
            ("03 fa 01 01 01 00 00 00 00 00 01 00 04", Key::Button(0), "A"),
            ("03 fa 02 01 01 00 00 00 00 00 01 01 19", Key::Button(1), "Ctrl+V"),
            // Leftovers of a longer binding follow the media usage.
            (
                "03 fa 06 01 02 00 00 00 00 00 01 b6 00 00 04 00 05 00 06 00 07",
                Key::Button(5),
                "MediaPrevious",
            ),
            ("03 fa 10 01 02 00 00 00 00 00 01 ea", Key::Knob(0, KnobAction::RotateCcw), "VolumeDown"),
            ("03 fa 14 01 02 00 00 00 00 00 01 8a 01", Key::Knob(1, KnobAction::Press), "LaunchMail"),
            ("03 fa 15 01 02 00 00 00 00 00 01 6f", Key::Knob(1, KnobAction::RotateCw), "BrightnessUp"),
        ];
        for (record, key, action) in cases {
            assert_eq!(kb.decode(&hex(record)).unwrap(), (key, Some(Action::parse(action).unwrap())), "{record}");
        }
    }

    #[test]
    fn decoding_a_written_binding_gives_it_back() {
        let kb = Keyboard884x::new(12, 2).unwrap();
        let actions = [
            Action::parse("Ctrl+Shift+F13").unwrap(),
            Action::parse("Alt").unwrap(),
            Action::parse_sequence(&["Ctrl+A", "Ctrl+C", "B"], 0).unwrap(),
            Action::parse("MediaPlayPause").unwrap(),
            Action::parse("LaunchApp2").unwrap(),
            Action::parse("Shift+MouseRight").unwrap(),
            Action::parse("Ctrl+WheelDown").unwrap(),
        ];
        for key in [Key::Button(11), Key::Knob(1, KnobAction::RotateCw)] {
            for action in &actions {
                let mut record = kb.bind(2, key, action).unwrap()[0];
                record[1] = 0xFA;
                assert_eq!(kb.decode(&record).unwrap(), (key, Some(action.clone())), "{key}: {action}");
            }
        }
    }

    #[test]
    fn decoding_rejects_what_the_layout_does_not_have() {
        let kb = Keyboard884x::new(6, 1).unwrap();
        assert!(kb.decode(&hex("03 fa 07 01 01 00 00 00 00 00 01 00 04")).is_err());
        assert!(kb.decode(&hex("03 fa 13 01 01 00 00 00 00 00 01 00 04")).is_err());
        assert!(kb.decode(&hex("03 fe 01 01 01 00 00 00 00 00 01 00 04")).is_err());
        assert_eq!(kb.decode(&hex("03 fa 01 01 00")).unwrap(), (Key::Button(0), None));
    }

    #[test]
    fn raw_packets_refuse_firmware_update_and_model_change() {
        assert_eq!(trimmed(&parse_raw("03 fd feff").unwrap()), [0x03, 0xFD, 0xFE, 0xFF]);
        for input in ["03 ef ef ef", "03EF", "03 fc fc 0c 02", "03FC", "04 fd", "03 f", "zz", ""] {
            assert!(parse_raw(input).is_err(), "{input:?}");
        }
        assert!(parse_raw(&"03".repeat(65)).is_err());
    }

    /// The bytes are those the vendor's software stores for an LED setting. "1 blue" lit the author's 0x8840 blue.
    #[test]
    fn led_messages() {
        let packets = Keyboard884x::led(0, LedMode::parse("1 blue").unwrap()).unwrap();
        assert_packets(
            &packets,
            &[&[0x03, 0xFE, 0xB0, 0x01, 0x08, 0, 0, 0, 0, 0, 0x01, 0x00, 0x61], &[0x03, 0xFD, 0xFE, 0xFF]],
        );
    }
}
