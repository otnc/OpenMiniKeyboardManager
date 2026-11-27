// Copyright (C) 2026 otoneko.
// SPDX-License-Identifier: MIT

//! What a key of the keyboard sends, written as in the hotkey settings of Volm: "Ctrl+Shift+Q", "F13", "MediaPlayPause".

use std::fmt;

use anyhow::{Result, anyhow, ensure};

/// Modifier bits as the HID keyboard report and the keyboard's firmware store them. Each name means the left-hand key.
pub mod modifier {
    pub const CTRL: u8 = 0x01;
    pub const SHIFT: u8 = 0x02;
    pub const ALT: u8 = 0x04;
    pub const WIN: u8 = 0x08;
}

/// The order in which a combination names its modifiers.
const MODIFIER_NAMES: [(u8, &str); 4] = [
    (modifier::CTRL, "Ctrl"),
    (modifier::ALT, "Alt"),
    (modifier::SHIFT, "Shift"),
    (modifier::WIN, "Win"),
];

/// Keys other than letters, digits and F1 to F24, with their usage on the HID keyboard page (0x07).
const KEY_USAGES: &[(&str, u8)] = &[
    ("Enter", 0x28),
    ("Escape", 0x29),
    ("Backspace", 0x2A),
    ("Tab", 0x2B),
    ("Space", 0x2C),
    ("-", 0x2D),
    ("=", 0x2E),
    ("[", 0x2F),
    ("]", 0x30),
    ("\\", 0x31),
    (";", 0x33),
    ("'", 0x34),
    ("`", 0x35),
    (",", 0x36),
    (".", 0x37),
    ("/", 0x38),
    ("CapsLock", 0x39),
    ("PrintScreen", 0x46),
    ("ScrollLock", 0x47),
    ("Pause", 0x48),
    ("Insert", 0x49),
    ("Home", 0x4A),
    ("PageUp", 0x4B),
    ("Delete", 0x4C),
    ("End", 0x4D),
    ("PageDown", 0x4E),
    ("Right", 0x4F),
    ("Left", 0x50),
    ("Down", 0x51),
    ("Up", 0x52),
    ("NumLock", 0x53),
    ("NumDivide", 0x54),
    ("NumMultiply", 0x55),
    ("NumSubtract", 0x56),
    ("NumAdd", 0x57),
    ("NumEnter", 0x58),
    ("Num1", 0x59),
    ("Num2", 0x5A),
    ("Num3", 0x5B),
    ("Num4", 0x5C),
    ("Num5", 0x5D),
    ("Num6", 0x5E),
    ("Num7", 0x5F),
    ("Num8", 0x60),
    ("Num9", 0x61),
    ("Num0", 0x62),
    ("NumDecimal", 0x63),
    ("Apps", 0x65),
];

/// Keys on the HID consumer page (0x0C). The names match the virtual keys Windows makes of them.
const MEDIA_USAGES: &[(&str, u16)] = &[
    ("BrightnessUp", 0x6F),
    ("BrightnessDown", 0x70),
    ("MediaNext", 0xB5),
    ("MediaPrevious", 0xB6),
    ("MediaStop", 0xB7),
    ("MediaPlayPause", 0xCD),
    ("VolumeMute", 0xE2),
    ("VolumeUp", 0xE9),
    ("VolumeDown", 0xEA),
    ("LaunchMedia", 0x183),
    ("LaunchMail", 0x18A),
    ("LaunchApp2", 0x192),
    ("LaunchApp1", 0x194),
    ("BrowserSearch", 0x221),
    ("BrowserHome", 0x223),
    ("BrowserBack", 0x224),
    ("BrowserForward", 0x225),
    ("BrowserStop", 0x226),
    ("BrowserRefresh", 0x227),
    ("BrowserFavorites", 0x22A),
];

/// One chord of a key sequence: modifiers held while a key is pressed. `usage` is 0 for a chord of modifiers only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub modifiers: u8,
    pub usage: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseAction {
    /// Bits: 0x01 left, 0x02 right, 0x04 middle.
    Click(u8),
    /// Positive scrolls up.
    Wheel(i8),
}

/// What one key or knob action of the keyboard sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Chords typed one after another. `delay_ms` is the pause between them.
    Keys { chords: Vec<Chord>, delay_ms: u16 },
    /// A usage on the HID consumer page.
    Media(u16),
    /// `modifiers` takes only Ctrl, Shift and Alt.
    Mouse { action: MouseAction, modifiers: u8 },
}

impl Action {
    /// Reads one combination, such as "Ctrl+Shift+Q", "F13", "MediaPlayPause", "Ctrl+WheelUp" or "MouseLeft". Names are matched without regard to case. Codes without a name are written as "HID8A" (keyboard page), "Consumer18A" (consumer page) or "MouseButtons03".
    ///
    /// ```ignore
    /// assert_eq!(Action::parse("VolumeUp")?, Action::Media(0xE9));
    /// ```
    pub fn parse(s: &str) -> Result<Self> {
        let (modifiers, key) = split_modifiers(s)?;
        let consumer =
            strip_prefix_ignore_case(key, "Consumer").and_then(|hex| u16::from_str_radix(hex, 16).ok().filter(|&u| u != 0 && (1..=3).contains(&hex.len())));
        if let Some(usage) = lookup(MEDIA_USAGES, key).or(consumer) {
            ensure!(modifiers == 0, "media key {key:?} cannot take modifiers in {s:?}");
            return Ok(Action::Media(usage));
        }
        if let Some(action) = parse_mouse(key) {
            ensure!(modifiers & modifier::WIN == 0, "a mouse action takes only Ctrl, Shift and Alt in {s:?}");
            return Ok(Action::Mouse { action, modifiers });
        }
        Ok(Action::Keys {
            chords: vec![parse_chord(s)?],
            delay_ms: 0,
        })
    }

    /// Reads a key sequence: each item is a combination of keyboard keys, typed in order.
    pub fn parse_sequence<S: AsRef<str>>(items: &[S], delay_ms: u16) -> Result<Self> {
        ensure!(!items.is_empty(), "a key sequence needs at least one key");
        let chords = items.iter().map(|s| parse_chord(s.as_ref())).collect::<Result<_>>()?;
        Ok(Action::Keys { chords, delay_ms })
    }
}

fn parse_chord(s: &str) -> Result<Chord> {
    let (modifiers, key) = split_modifiers(s)?;
    if let Some(m) = modifier_bit(key) {
        // A modifier alone is held, so it can combine with keys pressed on the computer's keyboard.
        return Ok(Chord {
            modifiers: modifiers | m,
            usage: 0,
        });
    }
    let usage = key_usage(key).ok_or_else(|| anyhow!("unknown key {key:?} in {s:?}"))?;
    Ok(Chord { modifiers, usage })
}

/// Splits "Ctrl+Shift+Q" into the modifier bits and "Q". The last part is the key even when it is a modifier name, as in "Ctrl+Shift".
fn split_modifiers(s: &str) -> Result<(u8, &str)> {
    let s = s.trim();
    ensure!(!s.is_empty(), "empty key");
    let (head, key) = match s.rsplit_once('+') {
        Some((head, key)) => (head, key.trim()),
        None => ("", s),
    };
    let mut modifiers = 0;
    for part in head.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        modifiers |= modifier_bit(part).ok_or_else(|| anyhow!("{part:?} is not a modifier in {s:?}"))?;
    }
    ensure!(!key.is_empty(), "no key in {s:?}");
    Ok((modifiers, key))
}

fn modifier_bit(name: &str) -> Option<u8> {
    MODIFIER_NAMES.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).map(|(bit, _)| *bit)
}

fn key_usage(name: &str) -> Option<u8> {
    if let [c] = name.as_bytes() {
        match c.to_ascii_uppercase() {
            c @ b'A'..=b'Z' => return Some(0x04 + (c - b'A')),
            b'0' => return Some(0x27),
            c @ b'1'..=b'9' => return Some(0x1E + (c - b'1')),
            _ => {}
        }
    }
    if let Some(n) = name.strip_prefix(['F', 'f']).and_then(|n| n.parse::<u8>().ok()) {
        match n {
            1..=12 => return Some(0x3A + n - 1),
            13..=24 => return Some(0x68 + n - 13),
            _ => {}
        }
    }
    if let Some(hex) = strip_prefix_ignore_case(name, "HID") {
        // A raw usage for keys without a name, such as the Japanese 0x87 to 0x8B.
        return u8::from_str_radix(hex, 16).ok().filter(|&u| hex.len() == 2 && u >= 0x04);
    }
    lookup(KEY_USAGES, name)
}

fn parse_mouse(name: &str) -> Option<MouseAction> {
    let action = match name.to_ascii_lowercase().as_str() {
        "mouseleft" => MouseAction::Click(0x01),
        "mouseright" => MouseAction::Click(0x02),
        "mousemiddle" => MouseAction::Click(0x04),
        "wheelup" => MouseAction::Wheel(1),
        "wheeldown" => MouseAction::Wheel(-1),
        _ => {
            let hex = strip_prefix_ignore_case(name, "MouseButtons")?;
            let buttons = u8::from_str_radix(hex, 16).ok().filter(|&b| hex.len() == 2 && b != 0 && b <= 0x07)?;
            MouseAction::Click(buttons)
        }
    };
    Some(action)
}

fn lookup<T: Copy>(table: &[(&str, T)], name: &str) -> Option<T> {
    table.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| *v)
}

fn strip_prefix_ignore_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &s[prefix.len()..])
}

fn write_modifiers(f: &mut fmt::Formatter<'_>, modifiers: u8) -> fmt::Result {
    for (bit, name) in MODIFIER_NAMES {
        if modifiers & bit != 0 {
            write!(f, "{name}+")?;
        }
    }
    Ok(())
}

fn key_name(usage: u8) -> String {
    match usage {
        0x04..=0x1D => char::from(b'A' + usage - 0x04).to_string(),
        0x1E..=0x26 => char::from(b'1' + usage - 0x1E).to_string(),
        0x27 => "0".to_string(),
        0x3A..=0x45 => format!("F{}", usage - 0x3A + 1),
        0x68..=0x73 => format!("F{}", usage - 0x68 + 13),
        _ => KEY_USAGES
            .iter()
            .find(|(_, u)| *u == usage)
            .map_or_else(|| format!("HID{usage:02X}"), |(n, _)| n.to_string()),
    }
}

impl fmt::Display for Chord {
    /// Writes the chord as [`Action::parse`] reads it, modifiers in a fixed order.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.usage == 0 {
            let names: Vec<_> = MODIFIER_NAMES.iter().filter(|(b, _)| self.modifiers & b != 0).map(|(_, n)| *n).collect();
            return f.write_str(&names.join("+"));
        }
        write_modifiers(f, self.modifiers)?;
        f.write_str(&key_name(self.usage))
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Action::Keys { chords, delay_ms } => {
                let names: Vec<_> = chords.iter().map(Chord::to_string).collect();
                write!(f, "{}", names.join(", "))?;
                if *delay_ms != 0 {
                    write!(f, " (delay {delay_ms} ms)")?;
                }
                Ok(())
            }
            Action::Media(usage) => match MEDIA_USAGES.iter().find(|(_, u)| u == usage) {
                Some((name, _)) => f.write_str(name),
                None => write!(f, "Consumer{usage:03X}"),
            },
            Action::Mouse { action, modifiers } => {
                write_modifiers(f, *modifiers)?;
                match action {
                    MouseAction::Click(0x01) => f.write_str("MouseLeft"),
                    MouseAction::Click(0x02) => f.write_str("MouseRight"),
                    MouseAction::Click(0x04) => f.write_str("MouseMiddle"),
                    MouseAction::Click(buttons) => write!(f, "MouseButtons{buttons:02X}"),
                    MouseAction::Wheel(d) if *d > 0 => f.write_str("WheelUp"),
                    MouseAction::Wheel(_) => f.write_str("WheelDown"),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(chords: &[(u8, u8)]) -> Action {
        Action::Keys {
            chords: chords.iter().map(|&(modifiers, usage)| Chord { modifiers, usage }).collect(),
            delay_ms: 0,
        }
    }

    #[test]
    fn parses_combinations_as_hid_usages() {
        let cases: &[(&str, Action)] = &[
            ("A", keys(&[(0, 0x04)])),
            ("ctrl+c", keys(&[(modifier::CTRL, 0x06)])),
            ("Ctrl+Shift+Q", keys(&[(modifier::CTRL | modifier::SHIFT, 0x14)])),
            ("Shift+Ctrl+Q", keys(&[(modifier::CTRL | modifier::SHIFT, 0x14)])),
            ("Win+Alt+1", keys(&[(modifier::WIN | modifier::ALT, 0x1E)])),
            ("0", keys(&[(0, 0x27)])),
            ("F1", keys(&[(0, 0x3A)])),
            ("F12", keys(&[(0, 0x45)])),
            ("F13", keys(&[(0, 0x68)])),
            ("F24", keys(&[(0, 0x73)])),
            ("Ctrl+Shift", keys(&[(modifier::CTRL | modifier::SHIFT, 0)])),
            ("Num0", keys(&[(0, 0x62)])),
            ("HID8A", keys(&[(0, 0x8A)])),
            ("Ctrl+\\", keys(&[(modifier::CTRL, 0x31)])),
            ("MediaPlayPause", Action::Media(0xCD)),
            ("VolumeDown", Action::Media(0xEA)),
            ("LaunchApp2", Action::Media(0x192)),
            (
                "MouseLeft",
                Action::Mouse {
                    action: MouseAction::Click(0x01),
                    modifiers: 0,
                },
            ),
            (
                "Ctrl+WheelUp",
                Action::Mouse {
                    action: MouseAction::Wheel(1),
                    modifiers: modifier::CTRL,
                },
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(&Action::parse(input).unwrap(), expected, "{input}");
        }
    }

    #[test]
    fn rejects_what_the_keyboard_cannot_send() {
        // "+" has no usage of its own on the HID keyboard page; it is Shift and "=".
        for input in [
            "",
            "F25",
            "F0",
            "Hyper+A",
            "Ctrl+",
            "Ctrl++",
            "Ctrl+VolumeUp",
            "Win+MouseLeft",
            "Q+Ctrl",
            "HID03",
            "HID1",
            "Consumer0",
            "Consumer1234",
            "MouseButtons08",
            "MouseButtons00",
        ] {
            assert!(Action::parse(input).is_err(), "{input:?} should be rejected");
        }
    }

    #[test]
    fn writes_back_what_it_reads() {
        for input in [
            "Ctrl+Shift+Q",
            "F13",
            "Alt+Win",
            "MediaPlayPause",
            "Shift+WheelDown",
            "Num5",
            "HID8A",
            "Ctrl+-",
            "BrightnessDown",
            "Consumer123",
            "MouseButtons03",
        ] {
            assert_eq!(Action::parse(input).unwrap().to_string(), input);
        }
    }

    #[test]
    fn sequence_keeps_order_and_delay() {
        let action = Action::parse_sequence(&["Ctrl+A", "B"], 250).unwrap();
        assert_eq!(
            action,
            Action::Keys {
                chords: vec![
                    Chord {
                        modifiers: modifier::CTRL,
                        usage: 0x04
                    },
                    Chord { modifiers: 0, usage: 0x05 }
                ],
                delay_ms: 250,
            }
        );
        assert_eq!(action.to_string(), "Ctrl+A, B (delay 250 ms)");
        assert!(Action::parse_sequence(&["VolumeUp"], 0).is_err());
    }
}
