# OpenMiniKeyboardManager

<p align="center"><img src="assets/icon.png" alt="" width="128"></p>

:::kiritan{locale=en}
A Windows tool that writes key, knob and LED settings to cheap USB macro pads sold as "Mini Keyboard" (CH57x based, vendor ID `1189`). It replaces the vendor's software, and can also read back what the keyboard has.

> [!Note]
> OpenMiniKeyboardManager is not made or endorsed by the makers or sellers of these keyboards.

## Features

- Sets what each key and each knob action (turn left, press, turn right) sends, on each of the three layers.
- A key can send a combination such as `Ctrl+Shift+Q`, F13 to F24, a media key, a mouse click or the mouse wheel, or several combinations typed in order with a pause between them.
- Sets the LEDs of each layer: off, always lit, or lit when a key is pressed, in white or seven colors. Giving each layer its own color shows which layer is active.
- Reads the bindings the keyboard has now, and writes only the keys that differ. The number of writes the keyboard takes may be limited, so writing less helps it last.
- Asks the keyboard for its numbers of keys and knobs, so models with other layouts need no setup.
- Talks to the keyboard over HID: no USB driver (such as UsbDk or Zadig) needs to be installed, and no administrator rights are needed.
- Comes as a window for editing and writing bindings, and as a command-line tool, `minikeyboard`, that works with mapping files (JSON).

The window is in Japanese for now.

## Supported keyboards

| Vendor:Product ID | Status |
|---|---|
| `1189:8840` | Tested with a model with 12 keys and 2 knobs |
| `1189:8842`, `1189:8850` | Expected to work, since they take the same messages as `8840`; not tested |
| `1189:8890` | Not supported: it takes different messages |

To find the ID of your keyboard, open Device Manager, open the properties of its "HID Keyboard Device", and look at the hardware IDs on the Details tab. After installing, `minikeyboard list` shows the supported keyboards plugged in.

## Install

Download `OpenMiniKeyboardManager-Setup-<version>.exe` from [Releases](https://github.com/otnc/OpenMiniKeyboardManager/releases) and run it. It needs no administrator rights and installs into `%LOCALAPPDATA%\Programs\OpenMiniKeyboardManager`. The installer is not code-signed, so Windows SmartScreen may warn the first time you run it; choose "More info" and then "Run anyway".

Without the installer, extract `OpenMiniKeyboardManager-<version>-windows-amd64.zip` into any folder and run `OpenMiniKeyboardManager.exe`.

## Usage

### The window

1. Connect the keyboard with a USB cable. Settings cannot be written over Bluetooth.
2. Start OpenMiniKeyboardManager. It finds the keyboard and reads its bindings.
3. Choose a layer and a key or knob action, and type what it should send, as in `Ctrl+C`, `F13` or `MediaPlayPause`. "Record a key" takes the key you press next. Keys typed in order are separated by spaces, as in `Ctrl+A Ctrl+C`.
4. Choose the LED mode and color of the layer if you want.
5. Press "Write". The changes are listed for you to confirm, and only those are written.

Keys with a yellow border have changes that are not written yet. "Open file" and "Save file" read and write mapping files.

### The command line

`minikeyboard.exe` is installed next to `OpenMiniKeyboardManager.exe`.

| Command | What it does |
|---|---|
| `minikeyboard list` | Lists the supported keyboards plugged in |
| `minikeyboard info` | Shows the numbers of keys and knobs |
| `minikeyboard export [--out <file>]` | Saves the bindings the keyboard has as a mapping file |
| `minikeyboard validate <file>` | Checks a mapping file and shows what it binds |
| `minikeyboard upload <file> [--dry-run] [--force]` | Writes a mapping file, skipping keys the keyboard already has. `--force` writes every key, and `--dry-run` only shows the data it would send |
| `minikeyboard led <layer> <mode> <color>` | Sets the LEDs of a layer, as in `minikeyboard led 1 1 blue` |

### Mapping files

```json
{
  "layout": { "keys": 12, "knobs": 2 },
  "layers": [
    {
      "keys": ["F13", "Ctrl+C", "Ctrl+V", null, ["Ctrl+A", "Ctrl+C"], { "keys": ["A", "B"], "delay": 100 }],
      "knobs": [{ "ccw": "VolumeDown", "press": "VolumeMute", "cw": "VolumeUp" }],
      "led": "1 blue"
    }
  ]
}
```

- `layers` holds up to three layers. Keys are numbered from the top left, row by row.
- A key is a combination, a list of combinations typed in order, or `{ "keys": [...], "delay": <milliseconds> }` for a list with a pause of up to 6000 ms between items. `null` leaves the key as it is.
- Modifiers are `Ctrl`, `Alt`, `Shift` and `Win`. Keys are written as `A`, `1`, `F1` to `F24`, `Enter`, `Space`, `Up`, `Num0`, `-` and so on. A key without a name can be written as its HID usage, as in `HID8A`.
- Media keys are `MediaPlayPause`, `MediaNext`, `MediaPrevious`, `MediaStop`, `VolumeUp`, `VolumeDown`, `VolumeMute`, `BrightnessUp`, `BrightnessDown`, the `Browser…` keys and `LaunchMail`, `LaunchMedia`, `LaunchApp1`, `LaunchApp2`. Other consumer usages can be written as in `Consumer18A`.
- The mouse is `MouseLeft`, `MouseRight`, `MouseMiddle`, `WheelUp` and `WheelDown`, with `Ctrl`, `Alt` or `Shift` if needed.
- `led` is a mode and a color. Modes: `0` off, `1` always lit, `2` and `3` light the keys one after another when one is pressed, from the top right or from the bottom, `4` lights the top right key when one is pressed (as seen on the tested model). Colors: `white`, `red`, `orange`, `yellow`, `green`, `cyan`, `blue`, `purple`.
- `layout` can be left out. When it is given, writing checks it against the keyboard.

The names of keys are the same as those of the hotkeys of [Volm](https://github.com/otnc/Volm), so a key set to `F13` here can be bound to an action there.

## Limitations

- Over Bluetooth, the keyboard does not send F13 to F24. To use a key over Bluetooth, bind a combination such as `Ctrl+Alt+Shift+F1` instead.
- Running on battery, the keyboard turns its LEDs off; this cannot be changed by its settings.
- The keyboard cannot report its LED settings and the pauses in sequences. The window shows the ones it last wrote, which it keeps in `%APPDATA%\OpenMiniKeyboardManager\mapping.json`.
- Layers are switched with the button on the keyboard.

OpenMiniKeyboardManager never sends the commands that update the keyboard's firmware or change the model it reports.

## Contributing

Bug reports, suggestions and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for building, testing and the rules of the repository.

## License

Distributed under the [MIT License](LICENSE). The messages that program the keyboard are ported from [ch57x-keyboard-tool](https://github.com/kriomant/ch57x-keyboard-tool) (MIT). The licenses of the libraries built into OpenMiniKeyboardManager are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
:::

:::kiritan{locale=ja}
「Mini Keyboard」の名前で売られている安価な USB マクロパッド (CH57x 系、ベンダー ID `1189`) に、キー、ノブ、LED の設定を書き込む Windows 用のツールです。販売元のソフトの代わりに使えて、キーボードに今入っている設定を読み出すこともできます。

> [!Note]
> OpenMiniKeyboardManager は、これらのキーボードのメーカーや販売元が作ったものでも、認めたものでもありません。

## できること

- 3 つのレイヤーそれぞれで、キーとノブの操作 (左に回す、押す、右に回す) に送る入力を決められます。
- 送る入力には、`Ctrl+Shift+Q` のような組み合わせ、F13〜F24、メディアキー、マウスのクリックとホイールを使えます。複数の組み合わせを、間隔をあけて順に送ることもできます。
- レイヤーごとに LED を設定できます。消灯、常に点灯、キーを押したときに光る、の中から選び、色は白と 7 色から選べます。レイヤーごとに色を変えると、今どのレイヤーかが見てわかります。
- キーボードに今入っている割り当てを読み出し、違うキーだけを書き込みます。キーボードが書き込める回数には上限があるかもしれないので、書き込みを減らして長持ちさせます。
- キーとノブの数をキーボードに問い合わせるので、配置の違う機種でも設定なしで使えます。
- キーボードとは HID でやり取りします。USB のドライバー (UsbDk や Zadig など) を入れる必要はなく、管理者権限も要りません。
- 割り当てを編集して書き込む画面と、割り当てファイル (JSON) を扱うコマンドラインのツール `minikeyboard` があります。

## 対応しているキーボード

| ベンダー ID:製品 ID | 状況 |
|---|---|
| `1189:8840` | キー 12 個とノブ 2 個の機種で動作を確かめました |
| `1189:8842`、`1189:8850` | `8840` と同じ形式で書き込めるはずですが、確かめていません |
| `1189:8890` | 書き込みの形式が違うため、対応していません |

キーボードの ID は、デバイス マネージャーで「HID キーボード デバイス」のプロパティを開き、「詳細」タブのハードウェア ID で確かめられます。インストールしたあとなら、`minikeyboard list` で接続中の対応キーボードを表示できます。

## インストール

[Releases](https://github.com/otnc/OpenMiniKeyboardManager/releases) から `OpenMiniKeyboardManager-Setup-<バージョン>.exe` をダウンロードして実行します。管理者権限は要らず、`%LOCALAPPDATA%\Programs\OpenMiniKeyboardManager` に入ります。インストーラーにはコード署名がないため、初めて実行するときに Windows SmartScreen の警告が出ることがあります。そのときは「詳細情報」から「実行」を選んでください。

インストーラーを使わない場合は、`OpenMiniKeyboardManager-<バージョン>-windows-amd64.zip` を好きなフォルダーに展開して `OpenMiniKeyboardManager.exe` を実行します。

## 使い方

### 画面

1. キーボードを USB ケーブルでつなぎます。Bluetooth では設定を書き込めません。
2. OpenMiniKeyboardManager を起動します。キーボードを見つけて、今の割り当てを読み込みます。
3. レイヤーとキーまたはノブの操作を選び、送る入力を `Ctrl+C`、`F13`、`MediaPlayPause` のように入力します。「キーを押して記録」を押すと、次に押したキーが入ります。順に押すキーは、`Ctrl+A Ctrl+C` のようにスペースで区切ります。
4. 必要なら、そのレイヤーの LED のモードと色を選びます。
5. 「書き込む」を押します。変わる内容の一覧を確かめると、その分だけが書き込まれます。

枠が黄色のキーは、まだ書き込んでいない変更があるキーです。「ファイルを開く」と「ファイルに保存」で、割り当てファイルを読み書きできます。

### コマンドライン

`minikeyboard.exe` は `OpenMiniKeyboardManager.exe` と同じフォルダーに入ります。

| コマンド | 動作 |
|---|---|
| `minikeyboard list` | 接続中の対応キーボードを表示します |
| `minikeyboard info` | キーとノブの数を表示します |
| `minikeyboard export [--out <ファイル>]` | キーボードの今の割り当てを割り当てファイルとして保存します |
| `minikeyboard validate <ファイル>` | 割り当てファイルを検証し、内容を表示します |
| `minikeyboard upload <ファイル> [--dry-run] [--force]` | 割り当てファイルを書き込みます。キーボードと同じキーは飛ばします。`--force` はすべてのキーを書き込み、`--dry-run` は送るデータを表示するだけです |
| `minikeyboard led <レイヤー> <モード> <色>` | レイヤーの LED を設定します (例: `minikeyboard led 1 1 blue`) |

### 割り当てファイル

```json
{
  "layout": { "keys": 12, "knobs": 2 },
  "layers": [
    {
      "keys": ["F13", "Ctrl+C", "Ctrl+V", null, ["Ctrl+A", "Ctrl+C"], { "keys": ["A", "B"], "delay": 100 }],
      "knobs": [{ "ccw": "VolumeDown", "press": "VolumeMute", "cw": "VolumeUp" }],
      "led": "1 blue"
    }
  ]
}
```

- `layers` には最大 3 つのレイヤーを書きます。キーの番号は左上から行ごとに数えます。
- キーには、組み合わせを 1 つ、順に送る組み合わせの配列、または `{ "keys": [...], "delay": <ミリ秒> }` を書きます。`delay` は配列の項目の間隔で、6000 ミリ秒まで指定できます。`null` のキーは今の割り当てのまま残ります。
- 修飾キーは `Ctrl`、`Alt`、`Shift`、`Win` です。キーは `A`、`1`、`F1`〜`F24`、`Enter`、`Space`、`Up`、`Num0`、`-` のように書きます。名前のないキーは、`HID8A` のように HID の Usage で書けます。
- メディアキーは `MediaPlayPause`、`MediaNext`、`MediaPrevious`、`MediaStop`、`VolumeUp`、`VolumeDown`、`VolumeMute`、`BrightnessUp`、`BrightnessDown`、`Browser…` で始まるキー、`LaunchMail`、`LaunchMedia`、`LaunchApp1`、`LaunchApp2` です。そのほかの Consumer の Usage は `Consumer18A` のように書けます。
- マウスは `MouseLeft`、`MouseRight`、`MouseMiddle`、`WheelUp`、`WheelDown` です。必要なら `Ctrl`、`Alt`、`Shift` を付けられます。
- `led` にはモードと色を書きます。モードは、`0` が消灯、`1` が常に点灯、`2` がキーを押すと右上から順に光る、`3` がキーを押すと下から順に光る、`4` がキーを押すと右上のキーが光る、です (動作を確かめた機種での光り方です)。色は `white`、`red`、`orange`、`yellow`、`green`、`cyan`、`blue`、`purple` です。
- `layout` は省略できます。書いた場合は、書き込むときにキーボードと合っているかを確かめます。

キーの名前は [Volm](https://github.com/otnc/Volm) のホットキーと同じです。ここで `F13` を割り当てたキーに、Volm で動作を割り当てられます。

## 制限

- Bluetooth でつないでいるときは、F13〜F24 が送られません。Bluetooth でも使うキーには、`Ctrl+Alt+Shift+F1` のような組み合わせを割り当ててください。
- 電池で動いているときは、キーボードが LED を消します。キーボードの設定では変えられません。
- LED の設定と、順に送るキーの間隔は、キーボードから読み出せません。画面には最後に書き込んだ値を表示します。この値は `%APPDATA%\OpenMiniKeyboardManager\mapping.json` に保存されます。
- レイヤーはキーボードのボタンで切り替えます。

OpenMiniKeyboardManager は、キーボードのファームウェアを更新するコマンドと、キーボードが名乗る機種を変えるコマンドを送りません。

## 貢献

不具合の報告、機能の提案、プルリクエストを歓迎します。ビルド、テスト、リポジトリの決まりは [CONTRIBUTING.ja.md](CONTRIBUTING.ja.md) にあります。

## ライセンス

[MIT License](LICENSE) で公開しています。キーボードに書き込むメッセージの組み立ては、[ch57x-keyboard-tool](https://github.com/kriomant/ch57x-keyboard-tool) (MIT) から移植しました。OpenMiniKeyboardManager に組み込んでいるライブラリのライセンスは、[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) にあります。
:::
