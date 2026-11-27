// Copyright (C) 2026 otoneko.
// SPDX-License-Identifier: MIT

//! A guided experiment for finding what the keyboard's LEDs can do beyond what the vendor's software offers. It sends one LED setting at a time, asks the person watching the keyboard what they see, and appends each answer to a log.

use std::fs::OpenOptions;
use std::io::{BufRead, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::device::Keyboard;
use crate::protocol::{PACKET_LEN, Packet, led_record};

const BLUE: u8 = 0x61;

struct Trial {
    label: String,
    packet: Packet,
    /// Whether to send the message that makes the keyboard store the setting.
    commit: bool,
}

impl Trial {
    fn new(label: impl Into<String>, packet: Packet) -> Self {
        Self {
            label: label.into(),
            packet,
            commit: true,
        }
    }
}

/// Round 1 tries every mode with blue, every color with mode 1, every mode with color 0, then the vendor record with each byte that ch57x-keyboard-tool sets added in turn.
fn round_1(layer: u8) -> Vec<Trial> {
    let mut trials = Vec::new();
    for mode in 0..16u8 {
        trials.push(Trial::new(
            format!("モード {mode}、色 6 (コード {:02x})", 0x60 | mode),
            led_record(layer, 0x60 | mode, &[]),
        ));
    }
    for color in 0..16u8 {
        trials.push(Trial::new(
            format!("モード 1、色 {color} (コード {:02x})", color << 4 | 1),
            led_record(layer, color << 4 | 1, &[]),
        ));
    }
    for mode in 0..16u8 {
        trials.push(Trial::new(format!("モード {mode}、色 0 (コード {mode:02x})"), led_record(layer, mode, &[])));
    }
    for (index, value) in [(5, 0x05), (6, 0x05), (7, 0x01), (8, 0x01), (9, 0x05), (11, 0x34)] {
        trials.push(Trial::new(
            format!("コード 61、バイト {index} を {value:02x} に"),
            led_record(layer, BLUE, &[(index, value)]),
        ));
    }
    trials
}

/// Round 2 watches modes 2 to 4 while keys are pressed, checks whether a setting sent without the commit message shows at once, and checks the LEDs with the wireless switch on.
fn round_2(layer: u8) -> Vec<Trial> {
    let mut trials = Vec::new();
    for (mode, what) in [(2, "モード 2、赤"), (3, "モード 3、赤"), (4, "モード 4、赤")] {
        trials.push(Trial::new(
            format!("{what}: キーを 1 個ずつ何回か押したあと、何個か続けて速く押して。どう光った？"),
            led_record(layer, 0x10 | mode, &[]),
        ));
    }
    trials.push(Trial::new("青 (確定あり): 青になってる？", led_record(layer, BLUE, &[])));
    trials.push(Trial {
        label: "緑 (確定なし): 緑に変わった？ 青のまま？".into(),
        packet: led_record(layer, 0x41, &[]),
        commit: false,
    });
    trials.push(Trial {
        label: "赤 (確定なし): 赤に変わった？".into(),
        packet: led_record(layer, 0x11, &[]),
        commit: false,
    });
    trials.push(Trial::new("青 (確定あり): 青に戻った？", led_record(layer, BLUE, &[])));
    trials.push(Trial::new(
        "青 (確定あり): ケーブルを挿したまま側面のスイッチを無線側にして、そのあと戻して。LED はどうなった？",
        led_record(layer, BLUE, &[]),
    ));
    trials
}

/// Runs round 1 or 2 on the console, logging to `log`. Typing "q" stops it; the keys are set back to blue (mode 1, color 6) at the end.
pub fn run(keyboard: &Keyboard, layer: u8, round: u8, log: &Path) -> Result<()> {
    let trials = match round {
        1 => round_1(layer),
        2 => round_2(layer),
        _ => bail!("there are rounds 1 and 2"),
    };
    let mut log_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .with_context(|| format!("open {}", log.display()))?;
    println!(
        "レイヤー {} で {} 個の設定を試します。設定ごとに、キーの光り方 (色、点滅、時間で変わるか、光らないか) を入力してください。",
        layer + 1,
        trials.len()
    );
    println!("何も入力せずに Enter で記録せずに次へ、q で中断します。答えは {} に記録します。", log.display());
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    for (i, trial) in trials.iter().enumerate() {
        if trial.commit {
            keyboard.send(&[trial.packet, commit()])?;
        } else {
            keyboard.send(&[trial.packet])?;
        }
        print!("[{}/{}] {} > ", i + 1, trials.len(), trial.label);
        std::io::stdout().flush()?;
        let Some(answer) = lines.next().transpose()? else { break };
        let answer = answer.trim();
        if answer.eq_ignore_ascii_case("q") {
            break;
        }
        if !answer.is_empty() {
            let hex: Vec<_> = crate::protocol::trimmed(&trial.packet).iter().map(|b| format!("{b:02x}")).collect();
            let stored = if trial.commit { "確定あり" } else { "確定なし" };
            writeln!(log_file, "round {round}\t{}\t{}\t{stored}\t{}", trial.label, hex.join(" "), answer)?;
        }
    }
    // The wireless check can leave the keyboard unreachable over USB; the answers are already logged by then.
    match keyboard.send(&[led_record(layer, BLUE, &[]), commit()]) {
        Ok(()) => println!("LED を青に戻しました。"),
        Err(e) => println!(
            "LED を青に戻せませんでした ({e:#})。キーボードを挿し直してから `minikeyboard led {} 1 blue` を実行してください。",
            layer + 1
        ),
    }
    Ok(())
}

fn commit() -> Packet {
    let mut p = [0; PACKET_LEN];
    p[..4].copy_from_slice(&[0x03, 0xFD, 0xFE, 0xFF]);
    p
}
