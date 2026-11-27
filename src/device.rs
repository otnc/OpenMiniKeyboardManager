// Copyright (C) 2026 otoneko.
// SPDX-License-Identifier: MIT

//! Finding the keyboard and sending packets to its configuration interface over HID, so no USB driver has to be installed.

use std::fmt;

use anyhow::{Context, Result, bail, ensure};
use hidapi::{DeviceInfo, HidApi, HidDevice};

use crate::config::Layout;
use crate::protocol::{self, PACKET_LEN, Packet};

pub const VENDOR_ID: u16 = 0x1189;
pub const SUPPORTED_PRODUCT_IDS: [u16; 3] = [0x8840, 0x8842, 0x8850];
/// The vendor-defined usage page of the configuration interface (MI_00). The other interfaces are the keyboard, mouse and media keys.
const CONFIG_USAGE_PAGE: u16 = 0xFF00;
/// Report ID and 64 data bytes, as the report descriptor of the configuration interface declares.
const REPORT_LEN: usize = 1 + PACKET_LEN;

#[derive(Debug, Clone)]
pub struct Found {
    pub product_id: u16,
    pub path: std::ffi::CString,
    pub product: Option<String>,
}

impl fmt::Display for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{VENDOR_ID:04x}:{:04x}", self.product_id)?;
        if let Some(name) = &self.product {
            write!(f, " {name}")?;
        }
        write!(f, " ({})", self.path.to_string_lossy())
    }
}

/// Lists the configuration interfaces of every supported keyboard plugged in.
pub fn find(api: &HidApi) -> Vec<Found> {
    api.device_list()
        .filter(|d| is_config_interface(d))
        .map(|d| Found {
            product_id: d.product_id(),
            path: d.path().to_owned(),
            product: d.product_string().map(str::to_owned),
        })
        .collect()
}

fn is_config_interface(d: &DeviceInfo) -> bool {
    d.vendor_id() == VENDOR_ID && SUPPORTED_PRODUCT_IDS.contains(&d.product_id()) && d.usage_page() == CONFIG_USAGE_PAGE
}

/// Opens the only supported keyboard plugged in. Fails when there is none or more than one.
pub fn open_single(api: &HidApi) -> Result<(Found, Keyboard)> {
    let found = find(api);
    let target = match found.as_slice() {
        [] => bail!("no supported keyboard is plugged in (vendor {VENDOR_ID:04x}, products {SUPPORTED_PRODUCT_IDS:04x?})"),
        [one] => one.clone(),
        _ => bail!("{} keyboards are plugged in; plug in only the one to program", found.len()),
    };
    let device = api.open_path(&target.path).with_context(|| format!("open {target}"))?;
    Ok((target, Keyboard { device }))
}

pub struct Keyboard {
    device: HidDevice,
}

impl Keyboard {
    /// Sends the packets in order as output reports.
    pub fn send(&self, packets: &[Packet]) -> Result<()> {
        for (i, p) in packets.iter().enumerate() {
            // Each packet starts with report ID 0x03, so it only needs the 65th byte of the report added.
            let mut report = [0u8; REPORT_LEN];
            report[..PACKET_LEN].copy_from_slice(p);
            let written = self
                .device
                .write(&report)
                .with_context(|| format!("send packet {} of {}", i + 1, packets.len()))?;
            ensure!(
                written == REPORT_LEN,
                "packet {} of {}: {written} of {REPORT_LEN} bytes were sent",
                i + 1,
                packets.len()
            );
        }
        Ok(())
    }

    /// Asks the keyboard for its numbers of keys and knobs.
    pub fn layout(&self) -> Result<Layout> {
        let answer = self
            .query(&protocol::LAYOUT_QUERY, 500)?
            .context("the keyboard did not answer the layout query")?;
        ensure!(
            answer.len() >= 4 && answer[..2] == [0x03, 0xFB],
            "unexpected answer to the layout query: {:02x?}",
            protocol::trimmed_slice(&answer)
        );
        Ok(Layout {
            keys: answer[2],
            knobs: answer[3],
        })
    }

    /// Reads the records of every key and knob action on `layer` (from 0), as [`protocol::Keyboard884x::decode`] takes them.
    pub fn read_layer(&self, layout: Layout, layer: u8) -> Result<Vec<Vec<u8>>> {
        let count = layout.keys as usize + 3 * layout.knobs as usize;
        let records = self.query_many(&protocol::read_layer(layout.keys, layout.knobs, layer + 1), count, 1000)?;
        ensure!(records.len() == count, "layer {}: {} of {count} records came back", layer + 1, records.len());
        Ok(records)
    }

    /// Sends one packet and returns the input report the keyboard answers with, report ID first, or `None` if nothing comes within `timeout_ms`.
    pub fn query(&self, packet: &Packet, timeout_ms: i32) -> Result<Option<Vec<u8>>> {
        Ok(self.query_many(packet, 1, timeout_ms)?.pop())
    }

    /// Sends one packet and collects up to `count` input reports in answer, stopping early when none comes within `timeout_ms`.
    pub fn query_many(&self, packet: &Packet, count: usize, timeout_ms: i32) -> Result<Vec<Vec<u8>>> {
        // Answers left over from an earlier command would be taken for this one's.
        let mut stale = [0u8; REPORT_LEN];
        while self.device.read_timeout(&mut stale, 0)? > 0 {}
        self.send(std::slice::from_ref(packet))?;
        let mut answers = Vec::with_capacity(count);
        for _ in 0..count {
            let mut answer = [0u8; REPORT_LEN];
            let n = self.device.read_timeout(&mut answer, timeout_ms)?;
            if n == 0 {
                break;
            }
            answers.push(answer[..n].to_vec());
        }
        Ok(answers)
    }
}
