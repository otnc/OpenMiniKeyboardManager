[English](CONTRIBUTING.md) | **日本語**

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
