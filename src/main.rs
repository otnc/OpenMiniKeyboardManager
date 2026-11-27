mod config;
mod device;
mod explore;
mod keymap;
mod protocol;

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use hidapi::HidApi;

use crate::config::{Layout, Mapping};
use crate::device::Keyboard;
use crate::keymap::Action;
use crate::protocol::{Key, Keyboard884x, LedMode, MAX_LAYERS, Packet};

/// Programs the keys and knobs of USB mini keyboards with vendor ID 1189.
#[derive(Parser)]
#[command(name = "minikeyboard", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List the supported keyboards plugged in.
    List,
    /// Show the keyboard's numbers of keys and knobs.
    Info,
    /// Save what the keyboard's keys and knobs are set to as a mapping file. LED settings cannot be read back.
    Export {
        /// Where to write; the console when left out.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Check a mapping file and show what it binds.
    Validate { file: PathBuf },
    /// Write a mapping file to the keyboard. Keys already set as the file says are skipped.
    Upload {
        file: PathBuf,
        /// Show the packets instead of sending them.
        #[arg(long)]
        dry_run: bool,
        /// Write every key in the file, even those already set so.
        #[arg(long)]
        force: bool,
    },
    /// Set the LEDs of a layer: a mode from 0 to 5 and a color, such as "1 blue".
    Led {
        /// Layer, from 1.
        layer: u8,
        #[arg(num_args = 1.., required = true)]
        mode: Vec<String>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Show the raw records of a layer as the keyboard sends them. For research.
    Read {
        /// Layer, from 1.
        layer: u8,
    },
    /// Send packets given in hexadecimal, one argument per packet, such as "03fd feff". For research.
    Raw {
        #[arg(num_args = 1.., required = true)]
        packets: Vec<String>,
    },
    /// Try LED settings beyond the vendor's one by one, asking what the keys do, and log the answers. For research.
    ExploreLed {
        /// Layer, from 1.
        #[arg(default_value_t = 1)]
        layer: u8,
        #[arg(long, default_value = "led-explore.tsv")]
        log: PathBuf,
        /// Which set of settings to try: 1 sweeps modes and colors, 2 checks the effects on key presses and settings sent without the commit message.
        #[arg(long, default_value_t = 1)]
        round: u8,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::List => {
            let found = device::find(&HidApi::new()?);
            if found.is_empty() {
                println!("No supported keyboard is plugged in.");
            }
            for f in found {
                println!("{f}");
            }
        }
        Command::Info => {
            let (target, keyboard) = device::open_single(&HidApi::new()?)?;
            let layout = keyboard.layout()?;
            println!("{target}");
            println!("{} keys, {} knobs", layout.keys, layout.knobs);
        }
        Command::Export { out } => {
            let (_, keyboard) = device::open_single(&HidApi::new()?)?;
            let layout = keyboard.layout()?;
            let layers = (0..MAX_LAYERS).map(|layer| read_bindings(&keyboard, layout, layer)).collect::<Result<Vec<_>>>()?;
            let file = config::file_from_keyboard(layout, &layers);
            let text = serde_json::to_string_pretty(&file)? + "\n";
            match out {
                Some(path) => {
                    std::fs::write(&path, text).with_context(|| format!("write {}", path.display()))?;
                    println!("Saved to {}.", path.display());
                }
                None => print!("{text}"),
            }
        }
        Command::Validate { file } => {
            let mapping = Mapping::load(&file)?;
            print_mapping(&mapping);
            println!("OK");
        }
        Command::Upload { file, dry_run, force } => upload(&Mapping::load(&file)?, dry_run, force)?,
        Command::Led { layer, mode, dry_run } => {
            anyhow::ensure!(layer >= 1, "layers are numbered from 1");
            let packets = Keyboard884x::led(layer - 1, LedMode::parse(&mode.join(" "))?)?;
            if dry_run {
                print_packets(&packets);
            } else {
                let (target, keyboard) = device::open_single(&HidApi::new()?)?;
                keyboard.send(&packets)?;
                println!("Sent {} packets to {target}.", packets.len());
            }
        }
        Command::Read { layer } => {
            anyhow::ensure!((1..=MAX_LAYERS).contains(&layer), "layers are numbered 1 to {MAX_LAYERS}");
            let (_, keyboard) = device::open_single(&HidApi::new()?)?;
            let layout = keyboard.layout()?;
            println!("{} keys, {} knobs", layout.keys, layout.knobs);
            for r in keyboard.read_layer(layout, layer - 1)? {
                let hex: Vec<_> = protocol::trimmed_slice(&r).iter().map(|b| format!("{b:02x}")).collect();
                println!("{}", hex.join(" "));
            }
        }
        Command::Raw { packets } => {
            let packets = packets.iter().map(|s| protocol::parse_raw(s)).collect::<Result<Vec<_>>>()?;
            let (target, keyboard) = device::open_single(&HidApi::new()?)?;
            keyboard.send(&packets)?;
            println!("Sent {} packets to {target}.", packets.len());
        }
        Command::ExploreLed { layer, log, round } => {
            anyhow::ensure!((1..=MAX_LAYERS).contains(&layer), "layers are numbered 1 to {MAX_LAYERS}");
            let (_, keyboard) = device::open_single(&HidApi::new()?)?;
            explore::run(&keyboard, layer - 1, round, &log)?;
        }
    }
    Ok(())
}

/// Reads and decodes every key and knob action on `layer` (from 0).
fn read_bindings(keyboard: &Keyboard, layout: Layout, layer: u8) -> Result<Vec<(Key, Option<Action>)>> {
    let decoder = Keyboard884x::new(layout.keys, layout.knobs)?;
    keyboard
        .read_layer(layout, layer)?
        .iter()
        .map(|record| decoder.decode(record).with_context(|| format!("layer {}", layer + 1)))
        .collect()
}

/// Writes the bindings of `mapping` that differ from what the keyboard has, or all of them with `force`. LED settings are always written, since the keyboard cannot report them.
fn upload(mapping: &Mapping, dry_run: bool, force: bool) -> Result<()> {
    let (target, keyboard) = device::open_single(&HidApi::new()?)?;
    let layout = keyboard.layout()?;
    if let Some(declared) = mapping.layout {
        anyhow::ensure!(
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

    let mut current: HashMap<(u8, Key), Option<Action>> = HashMap::new();
    if !force {
        let mut layers: Vec<u8> = mapping.bindings.iter().map(|(layer, _, _)| *layer).collect();
        layers.sort_unstable();
        layers.dedup();
        for layer in layers {
            for (key, action) in read_bindings(&keyboard, layout, layer)? {
                current.insert((layer, key), action);
            }
        }
    }

    let mut packets = Vec::new();
    let mut unchanged = 0;
    for (layer, key, action) in &mapping.bindings {
        // A delay is not in what the keyboard reports, so a sequence with one is always written.
        let same = matches!(current.get(&(*layer, *key)), Some(Some(now)) if now == action && !has_delay(action));
        if same {
            unchanged += 1;
            continue;
        }
        println!("layer {}, {key}: {action}", layer + 1);
        packets.extend(encoder.bind(*layer, *key, action)?);
    }
    for (layer, mode) in &mapping.leds {
        println!("layer {}, led: {mode}", layer + 1);
        packets.extend(Keyboard884x::led(*layer, *mode)?);
    }
    if unchanged > 0 {
        println!("{unchanged} keys already set as the file says were skipped.");
    }
    if dry_run {
        print_packets(&packets);
    } else if packets.is_empty() {
        println!("Nothing to write.");
    } else {
        keyboard.send(&packets)?;
        println!("Sent {} packets to {target}.", packets.len());
    }
    Ok(())
}

fn has_delay(action: &Action) -> bool {
    matches!(action, Action::Keys { delay_ms, .. } if *delay_ms != 0)
}

fn print_mapping(mapping: &Mapping) {
    for (layer, key, action) in &mapping.bindings {
        println!("layer {}, {key}: {action}", layer + 1);
    }
    for (layer, mode) in &mapping.leds {
        println!("layer {}, led: {mode}", layer + 1);
    }
}

fn print_packets(packets: &[Packet]) {
    for p in packets {
        let hex: Vec<_> = protocol::trimmed(p).iter().map(|b| format!("{b:02x}")).collect();
        println!("{}", hex.join(" "));
    }
}
