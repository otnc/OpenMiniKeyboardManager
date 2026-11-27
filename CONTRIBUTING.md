**English** | [日本語](CONTRIBUTING.ja.md)

# Contributing to OpenMiniKeyboardManager

Bug reports, suggestions and pull requests are welcome. This document explains how to set up, build and test OpenMiniKeyboardManager, and the rules of the repository.

## Before you start

- For a large change, open an issue first so that we can agree on it.
- Do not bring in code, images, icons or wording from the vendor's software or other apps. Use only what is made in this repository.
- Never add a way to send the commands that update the keyboard's firmware (`03 EF …`) or change the model it reports (`03 FC FC …`). A wrong one can leave a keyboard unusable.

## Development environment

- Windows 10 or 11 (x64). The keyboard is reached through the Windows HID API, so the crate builds for Windows only.
- Rust 1.95 or later, through [rustup](https://rustup.rs/), with the MSVC toolchain (Visual Studio Build Tools with the C++ workload)
- Node.js 18.3 or later, for the documents
- [Inno Setup 6](https://jrsoftware.org/isinfo.php), for the installer
- [cargo-about](https://github.com/EmbarkStudios/cargo-about) 0.9, for `THIRD_PARTY_NOTICES.md`: `cargo install --locked cargo-about --features cli`
- [uv](https://docs.astral.sh/uv/), only to draw the icon again

## Build and run

```sh
cargo run --bin OpenMiniKeyboardManager    # the window
cargo run --bin minikeyboard -- list       # the command-line tool
```

The executables for release are built with:

```sh
cargo build --release
```

which writes `target/release/OpenMiniKeyboardManager.exe` and `target/release/minikeyboard.exe`. To build the installer from them:

```sh
bash scripts/build-installer.sh 0.1.0
```

which writes `dist/OpenMiniKeyboardManager-Setup-0.1.0.exe`. The script is `installer/OpenMiniKeyboardManager.iss`.

## Layout of the code

| Path | What it holds |
|---|---|
| `src/main.rs` | The window's executable |
| `src/bin/minikeyboard.rs` | The command-line tool |
| `src/gui.rs` | The window (eframe) |
| `src/sync.rs` | Reading the keyboard and working out what to write, shared by both front ends |
| `src/device.rs` | Finding the keyboard and talking to its configuration interface over HID |
| `src/protocol.rs` | The messages the keyboard takes and sends; no I/O |
| `src/keymap.rs` | Key names and their HID usages |
| `src/config.rs` | Mapping files |
| `src/explore.rs` | A guided experiment for finding what the LEDs can do |

## Tests

```sh
cargo test
```

The tests need no keyboard: `protocol` builds and reads messages as bytes, and its tests compare them with bytes taken from ch57x-keyboard-tool's tests and from a real keyboard. Writing to a keyboard has no automated test, so check it by hand and write in the pull request what you checked, on which keyboard (`minikeyboard info`), and the result.

## Research commands

`minikeyboard` has commands for finding out how a keyboard behaves. They send what they are told, so use them with care.

| Command | What it does |
|---|---|
| `minikeyboard read <layer>` | Shows the raw records of a layer as the keyboard sends them |
| `minikeyboard raw <hex>...` | Sends packets given in hexadecimal, one argument per packet. It refuses the firmware update and model change commands |
| `minikeyboard explore-led [layer] [--round N] [--log <file>]` | Sends LED settings one by one and logs what you see |

Every write uses up some of the writes the keyboard takes, which may be limited. Write only what you need.

## Generated files

These files are generated. Do not edit them by hand; change their source and generate them again.

| File | Source | Command |
|---|---|---|
| `README.md`, `README.ja.md`, `CONTRIBUTING.md`, `CONTRIBUTING.ja.md` | `base/*.base.md` | `npm ci` once, then `npm run docs` |
| `THIRD_PARTY_NOTICES.md` | `Cargo.lock`, `about.toml`, `about.hbs` | `bash scripts/gen-notices.sh` |
| `assets/icon.png`, `assets/icon.ico` | `scripts/gen-icon.py` | `uv run scripts/gen-icon.py` |

The documents are built with [kiritan](https://github.com/otnc/kiritan): each `base/*.base.md` holds the English and Japanese text side by side in `:::kiritan{locale=…}` blocks. Change both languages together. `bash scripts/check-generated.sh` generates the documents and the notices again and fails if anything differs from what is committed. The icon is drawn again only when its script changes; `build.rs` puts it and the version information into the executables.

## Code rules

- Format with `cargo fmt` (`rustfmt.toml` sets 160 columns) and pass `cargo clippy --all-targets -- -D warnings`.

- Start every source file with these two lines:

  ```rust
  // Copyright (C) 2026 otoneko.
  // SPDX-License-Identifier: MIT
  ```

- Write code, comments, identifiers and test names in English. The window's text is in Japanese.

- Let names carry the meaning, and comment only what names cannot tell. Document what other modules use with `///`.

- Do not break lines in the middle of a sentence in comments and documents; break only between paragraphs and list items.

## CI

Every push and pull request runs `CI` on GitHub Actions.

| Job | What it checks |
|---|---|
| check | On Windows: `cargo fmt --check`, clippy, `cargo test`, `cargo build --release` and the installer. Keeps the executables as an artifact |
| generated | That the documents and `THIRD_PARTY_NOTICES.md` are up to date |
| release-rules | The tests of the scripts that choose the version of a release |

## Releases

A release is made by running the `release` workflow by hand from `main`. Give `version` as `patch`, `minor`, `major`, `prerelease` or an explicit version such as `1.2.0`, and optionally `preid`, such as `rc`, for a prerelease.

The workflow chooses the next tag, runs the same checks as `CI`, builds the executables with the version of the tag (no need to edit `Cargo.toml`), and creates a GitHub release with `OpenMiniKeyboardManager-Setup-<version>.exe`, `OpenMiniKeyboardManager-<version>-windows-amd64.zip` and `SHA256SUMS`.

## Commits and pull requests

- Write commit messages in English, in the imperative, such as `Add a window for editing bindings`.
- In a pull request, write why, what changed and how you checked it. For a change to the window, attach screenshots before and after.
- Contributions are published under the MIT License, as OpenMiniKeyboardManager is.
