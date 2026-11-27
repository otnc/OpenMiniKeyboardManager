:::kiritan{locale=en}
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
:::

:::kiritan{locale=ja}
# OpenMiniKeyboardManager への貢献

不具合の報告、機能の提案、プルリクエストを歓迎します。この文書では、OpenMiniKeyboardManager の開発環境の準備、ビルド、テストと、リポジトリの決まりを説明します。

## 始める前に

- 大きな変更は、作業を始める前に Issue で相談してください。
- 販売元のソフトやほかのアプリのコード、画像、アイコン、文言を持ち込まないでください。このリポジトリで作ったものだけを使います。
- キーボードのファームウェアを更新するコマンド (`03 EF …`) と、キーボードが名乗る機種を変えるコマンド (`03 FC FC …`) を送る機能は、決して足さないでください。間違えると、キーボードが使えなくなるおそれがあります。

## 開発環境

- Windows 10 または 11 (x64)。キーボードとは Windows の HID API でやり取りするので、Windows 向けにしかビルドできません。
- Rust 1.95 以降。[rustup](https://rustup.rs/) で入れ、MSVC のツールチェーン (C++ のワークロードを入れた Visual Studio Build Tools) を使います。
- Node.js 18.3 以降 (文書の生成に使います)
- [Inno Setup 6](https://jrsoftware.org/isinfo.php) (インストーラーの作成に使います)
- [cargo-about](https://github.com/EmbarkStudios/cargo-about) 0.9 (`THIRD_PARTY_NOTICES.md` の生成に使います)。`cargo install --locked cargo-about --features cli` で入れます。
- [uv](https://docs.astral.sh/uv/) (アイコンを描き直すときだけ使います)

## ビルドと実行

```sh
cargo run --bin OpenMiniKeyboardManager    # 画面
cargo run --bin minikeyboard -- list       # コマンドラインのツール
```

配布用の実行ファイルは次のコマンドで作ります。

```sh
cargo build --release
```

`target/release/OpenMiniKeyboardManager.exe` と `target/release/minikeyboard.exe` ができます。インストーラーは、これらを作ったあとで次のコマンドで作ります。

```sh
bash scripts/build-installer.sh 0.1.0
```

`dist/OpenMiniKeyboardManager-Setup-0.1.0.exe` ができます。スクリプトは `installer/OpenMiniKeyboardManager.iss` です。

## コードの構成

| パス | 内容 |
|---|---|
| `src/main.rs` | 画面の実行ファイル |
| `src/bin/minikeyboard.rs` | コマンドラインのツール |
| `src/gui.rs` | 画面 (eframe) |
| `src/sync.rs` | キーボードの読み出しと、書き込む差分の計算。画面とコマンドラインで共有します |
| `src/device.rs` | キーボードを探し、設定用のインターフェースと HID でやり取りします |
| `src/protocol.rs` | キーボードとやり取りするメッセージ。入出力はしません |
| `src/keymap.rs` | キーの名前と HID の Usage |
| `src/config.rs` | 割り当てファイル |
| `src/explore.rs` | LED で何ができるかを調べる対話式の実験 |

## テスト

```sh
cargo test
```

テストにキーボードは要りません。`protocol` はメッセージをバイト列として組み立てて読むだけで、テストでは ch57x-keyboard-tool のテストのバイト列や、実機から読み出したバイト列と比べます。キーボードへの書き込みには自動テストがないので、手で確かめてください。プルリクエストには、確かめたこと、使ったキーボード (`minikeyboard info` の出力)、結果を書いてください。

## 調査用のコマンド

`minikeyboard` には、キーボードの動きを調べるためのコマンドがあります。指示されたとおりに送るので、注意して使ってください。

| コマンド | 動作 |
|---|---|
| `minikeyboard read <レイヤー>` | レイヤーのレコードを、キーボードが送ったまま表示します |
| `minikeyboard raw <16 進>...` | 16 進で書いたパケットを、1 引数に 1 つずつ送ります。ファームウェアの更新と機種の変更のコマンドは断ります |
| `minikeyboard explore-led [レイヤー] [--round N] [--log <ファイル>]` | LED の設定を 1 つずつ送り、見えた光り方を記録します |

キーボードに書き込むたびに、上限があるかもしれない書き込み回数を使います。必要なものだけを書き込んでください。

## 生成するファイル

次のファイルは生成します。手で編集せず、元のファイルを直してから生成し直してください。

| ファイル | 元のファイル | 生成するコマンド |
|---|---|---|
| `README.md`、`README.ja.md`、`CONTRIBUTING.md`、`CONTRIBUTING.ja.md` | `base/*.base.md` | 最初に一度 `npm ci`、そのあと `npm run docs` |
| `THIRD_PARTY_NOTICES.md` | `Cargo.lock`、`about.toml`、`about.hbs` | `bash scripts/gen-notices.sh` |
| `assets/icon.png`、`assets/icon.ico` | `scripts/gen-icon.py` | `uv run scripts/gen-icon.py` |

文書は [kiritan](https://github.com/otnc/kiritan) で作ります。`base/*.base.md` には、英語と日本語の文章を `:::kiritan{locale=…}` のブロックに分けて並べて書きます。直すときは両方の言語をそろえて直してください。`bash scripts/check-generated.sh` は、文書と `THIRD_PARTY_NOTICES.md` を生成し直して、コミットされたものと違えば失敗します。アイコンは、スクリプトを変えたときだけ描き直します。アイコンとバージョン情報は、`build.rs` が実行ファイルに入れます。

## コードの決まり

- `cargo fmt` で整形し (`rustfmt.toml` で 1 行 160 文字にしています)、`cargo clippy --all-targets -- -D warnings` を通してください。
- ソースファイルの先頭には、次の 2 行を入れてください。

  ```rust
  // Copyright (C) 2026 otoneko.
  // SPDX-License-Identifier: MIT
  ```

- コード、コメント、識別子、テスト名は英語で書きます。画面の文言は日本語です。
- 名前で意味が伝わるようにし、コメントは名前だけではわからないことにだけ書きます。ほかのモジュールから使うものには `///` で説明を書きます。
- コメントと文書は、文の途中で改行しません。改行するのは、段落や箇条書きの区切りだけにします。

## CI

プッシュとプルリクエストのたびに、GitHub Actions の `CI` が次を確かめます。

| ジョブ | 内容 |
|---|---|
| check | Windows で `cargo fmt --check`、clippy、`cargo test`、`cargo build --release`、インストーラーのビルドを実行し、実行ファイルを成果物として残します |
| generated | 文書と `THIRD_PARTY_NOTICES.md` が最新かを確かめます |
| release-rules | リリースのバージョンを決めるスクリプトのテスト |

## リリース

リリースは、GitHub Actions の `release` を `main` から手動で実行して作ります。`version` には `patch`、`minor`、`major`、`prerelease` のどれか、または `1.2.0` のようなバージョンを入れます。プレリリースでは、`preid` に `rc` のような識別子を入れられます。

`release` は、次のタグを決め、`CI` と同じ検査を通してから、タグのバージョンで実行ファイルを作ります (`Cargo.toml` を書き換える必要はありません)。最後に `OpenMiniKeyboardManager-Setup-<バージョン>.exe`、`OpenMiniKeyboardManager-<バージョン>-windows-amd64.zip`、`SHA256SUMS` を付けた GitHub Release を作ります。

## コミットとプルリクエスト

- コミットメッセージは英語で、`Add a window for editing bindings` のように命令形で書きます。
- プルリクエストには、変えた理由、変えた内容、確かめた方法を書いてください。画面を変えたときは、変更前と変更後のスクリーンショットを付けてください。
- 送っていただいた変更は、OpenMiniKeyboardManager と同じ MIT License で公開します。
:::
