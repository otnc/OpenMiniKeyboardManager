// Copyright (C) 2026 otoneko.
// SPDX-License-Identifier: MIT

//! Programs USB mini keyboards with vendor ID 1189 (CH57x macro pads) over HID: key and knob bindings per layer, and LEDs.

pub mod config;
pub mod device;
pub mod explore;
pub mod gui;
pub mod keymap;
pub mod protocol;
pub mod sync;
