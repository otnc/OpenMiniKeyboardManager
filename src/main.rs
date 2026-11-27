// Copyright (C) 2026 otoneko.
// SPDX-License-Identifier: MIT

//! The window for editing and writing the keyboard's bindings.

#![windows_subsystem = "windows"]

fn main() -> anyhow::Result<()> {
    open_mini_keyboard_manager::gui::run()
}
