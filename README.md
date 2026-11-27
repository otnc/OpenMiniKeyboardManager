# OpenMiniKeyboardManager

**English** | [日本語](README.ja.md)

<p align="center"><img src="assets/icon.png" alt="" width="128"></p>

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

Distributed under the [MIT License](LICENSE). The messages that program the keyboard are ported from [ch57x-keyboard-tool](https://github.com/kriomant/ch57x-keyboard-tool) (MIT). The licenses of the libraries built into OpenMiniKeyboardManager are in [THIRD\_PARTY\_NOTICES.md](THIRD_PARTY_NOTICES.md).
