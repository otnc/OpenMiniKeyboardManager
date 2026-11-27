// Copyright (C) 2026 otoneko.
// SPDX-License-Identifier: MIT

//! Puts the icon and the version information into the Windows executables.

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/icon.ico")
        .set("ProductName", "OpenMiniKeyboardManager")
        .set("FileDescription", "OpenMiniKeyboardManager")
        .set("CompanyName", "otoneko.")
        .set("LegalCopyright", "Copyright (C) 2026 otoneko.");
    resource.compile()
}
