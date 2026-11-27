// Copyright (C) 2026 otoneko.
// SPDX-License-Identifier: MIT

//! The window for editing the keyboard's bindings and LEDs and writing them.
//!
//! The keyboard is the source of truth for bindings: they are read from it when it is connected. LED settings cannot be read back, so the last ones written are kept in the saved mapping file and shown from there.

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context as _, Result, anyhow};
use eframe::egui::{self, Color32, RichText};
use hidapi::HidApi;

use crate::config::{self, Layout, Mapping};
use crate::device::{self, Keyboard};
use crate::keymap::Action;
use crate::protocol::{Key, KnobAction, LED_COLORS, LedMode, MAX_LAYERS};
use crate::sync::{self, KeyboardState, Plan};

/// Opens the window and runs until it is closed.
pub fn run() -> Result<()> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).context("read the window icon")?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_title("OpenMiniKeyboardManager")
            .with_inner_size([960.0, 620.0])
            .with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("OpenMiniKeyboardManager", options, Box::new(|_| Ok(Box::new(App::new())))).map_err(|e| anyhow!("{e}"))
}

const LED_MODE_NAMES: [&str; 5] = ["消灯", "常に点灯", "押すと右上から順に光る", "押すと下から順に光る", "押すと右上のキーが光る"];
const LED_COLOR_NAMES: [&str; 8] = ["白", "赤", "オレンジ", "黄", "緑", "シアン", "青", "紫"];

/// Keys that are hard to record by pressing them, offered in a list.
const PRESETS: &[(&str, &[&str])] = &[
    (
        "拡張キー",
        &["F13", "F14", "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24"],
    ),
    (
        "メディア",
        &[
            "MediaPlayPause",
            "MediaNext",
            "MediaPrevious",
            "MediaStop",
            "VolumeUp",
            "VolumeDown",
            "VolumeMute",
            "BrightnessUp",
            "BrightnessDown",
        ],
    ),
    ("マウス", &["MouseLeft", "MouseRight", "MouseMiddle", "WheelUp", "WheelDown"]),
];

struct Connection {
    name: String,
    keyboard: Keyboard,
    layout: Layout,
    on_keyboard: KeyboardState,
}

enum Status {
    Info(String),
    Error(String),
}

struct App {
    api: Option<HidApi>,
    connection: Option<Connection>,
    /// The layout of the connected keyboard, or of the saved file when none is connected.
    layout: Option<Layout>,
    /// The text of each binding being edited, as Volm writes hotkeys. Empty leaves the key as it is on the keyboard.
    texts: HashMap<(u8, Key), String>,
    /// The pause between the keys of a sequence, in milliseconds. Kept apart from the text so that editing the keys keeps it.
    delays: HashMap<(u8, Key), u16>,
    /// The delays last written, as saved; the keyboard cannot report them.
    delays_written: HashMap<(u8, Key), u16>,
    leds: [Option<LedMode>; MAX_LAYERS as usize],
    /// The LED settings last written, as saved; LEDs are written only when they differ from these.
    leds_written: [Option<LedMode>; MAX_LAYERS as usize],
    layer: u8,
    selected: Key,
    recording: bool,
    status: Option<Status>,
    pending: Option<Plan>,
}

impl App {
    fn new() -> Self {
        let mut app = Self::empty();
        if let Err(e) = app.load_saved() {
            app.status = Some(Status::Error(format!("保存した設定を読めませんでした: {e:#}")));
        }
        app.connect();
        app
    }

    fn empty() -> Self {
        Self {
            api: None,
            connection: None,
            layout: None,
            texts: HashMap::new(),
            delays: HashMap::new(),
            delays_written: HashMap::new(),
            leds: [None; MAX_LAYERS as usize],
            leds_written: [None; MAX_LAYERS as usize],
            layer: 0,
            selected: Key::Button(0),
            recording: false,
            status: None,
            pending: None,
        }
    }

    fn load_saved(&mut self) -> Result<()> {
        let path = saved_path()?;
        if !path.exists() {
            return Ok(());
        }
        let mapping = Mapping::load(&path)?;
        self.layout = mapping.layout;
        self.take_mapping(&mapping);
        self.delays_written = self.delays.clone();
        self.leds_written = self.leds;
        Ok(())
    }

    /// Puts the bindings, delays and LED settings of `mapping` into the editor. Keys the mapping leaves out keep what the editor had.
    fn take_mapping(&mut self, mapping: &Mapping) {
        for (layer, key, action) in &mapping.bindings {
            self.texts.insert((*layer, *key), action_text(action));
            match action {
                Action::Keys { delay_ms, .. } if *delay_ms != 0 => self.delays.insert((*layer, *key), *delay_ms),
                _ => self.delays.remove(&(*layer, *key)),
            };
        }
        for (layer, mode) in &mapping.leds {
            self.leds[*layer as usize] = Some(*mode);
        }
    }

    fn open_file(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("割り当てファイル", &["json"]).pick_file() else {
            return;
        };
        let result = Mapping::load(&path).and_then(|mapping| {
            if let Some(layout) = self.layout {
                mapping.check_fits(layout)?;
            }
            Ok(mapping)
        });
        match result {
            Ok(mapping) => {
                self.take_mapping(&mapping);
                self.status = Some(Status::Info(format!(
                    "{} を読み込みました。書き込むまでキーボードは変わりません。",
                    file_name(&path)
                )));
            }
            Err(e) => self.status = Some(Status::Error(format!("ファイルを読み込めませんでした: {e:#}"))),
        }
    }

    fn save_file(&mut self) {
        let Some(layout) = self.layout else { return };
        let Some(path) = rfd::FileDialog::new()
            .add_filter("割り当てファイル", &["json"])
            .set_file_name("mapping.json")
            .save_file()
        else {
            return;
        };
        let result = (|| -> Result<()> {
            let layers = (0..MAX_LAYERS)
                .map(|layer| {
                    let mut keys: Vec<_> = self.texts.keys().filter(|(l, _)| *l == layer).map(|(_, key)| *key).collect();
                    keys.sort_by_key(|key| key_order(*key));
                    keys.into_iter()
                        .map(|key| Ok((key, self.editor_action((layer, key))?)))
                        .collect::<Result<Vec<_>>>()
                })
                .collect::<Result<Vec<_>>>()?;
            write_mapping_file(&path, layout, &layers, &self.leds)
        })();
        self.status = Some(match result {
            Ok(()) => Status::Info(format!("{} に保存しました。", file_name(&path))),
            Err(e) => Status::Error(format!("保存できませんでした: {e:#}")),
        });
    }

    /// What the editor holds for one key: its text read as an action, with its delay when it is a sequence.
    fn editor_action(&self, at: (u8, Key)) -> Result<Option<Action>> {
        let text = self.texts.get(&at).map(String::as_str).unwrap_or_default();
        let action = parse_text(text).with_context(|| format!("レイヤー {}、{}", at.0 + 1, key_label(at.1)))?;
        Ok(action.map(|action| match action {
            Action::Keys { chords, .. } if chords.len() > 1 => Action::Keys {
                chords,
                delay_ms: self.delays.get(&at).copied().unwrap_or(0),
            },
            other => other,
        }))
    }

    /// What the keyboard has, with the delays last written filled in, since the keyboard does not report them.
    fn on_keyboard(&self) -> Option<KeyboardState> {
        let connection = self.connection.as_ref()?;
        let mut state = connection.on_keyboard.clone();
        for (at, action) in &mut state {
            if let (Some(Action::Keys { delay_ms, .. }), Some(written)) = (action.as_mut(), self.delays_written.get(at)) {
                *delay_ms = *written;
            }
        }
        Some(state)
    }

    fn is_changed(&self, at: (u8, Key), on_keyboard: Option<&KeyboardState>) -> bool {
        let Some(on_keyboard) = on_keyboard else { return false };
        match self.editor_action(at) {
            Ok(None) => false,
            Ok(Some(action)) => on_keyboard.get(&at).and_then(Option::as_ref) != Some(&action),
            Err(_) => true,
        }
    }

    /// Finds the keyboard and reads its bindings into the editor, replacing what was there.
    fn connect(&mut self) {
        self.connection = None;
        let result = (|| -> Result<Connection> {
            let api = match self.api.as_mut() {
                Some(api) => {
                    api.refresh_devices()?;
                    api
                }
                None => self.api.insert(HidApi::new()?),
            };
            let (target, keyboard) = device::open_single(api)?;
            let layout = keyboard.layout()?;
            let on_keyboard = sync::read_all(&keyboard, layout)?;
            Ok(Connection {
                name: format!("{:04x}:{:04x}", device::VENDOR_ID, target.product_id),
                keyboard,
                layout,
                on_keyboard,
            })
        })();
        match result {
            Ok(connection) => {
                self.texts = connection
                    .on_keyboard
                    .iter()
                    .map(|(at, action)| (*at, action.as_ref().map(action_text).unwrap_or_default()))
                    .collect();
                self.delays = self.delays_written.clone();
                self.layout = Some(connection.layout);
                self.status = Some(Status::Info("キーボードから読み込みました。".into()));
                self.connection = Some(connection);
            }
            Err(e) => self.status = Some(Status::Error(format!("キーボードに接続できませんでした: {e:#}"))),
        }
    }

    /// The bindings and LED settings to write, or the first binding that cannot be read.
    fn mapping(&self) -> Result<Mapping> {
        let mut bindings = Vec::new();
        let mut keys: Vec<_> = self.texts.keys().copied().collect();
        keys.sort_by_key(|(layer, key)| (*layer, key_order(*key)));
        for (layer, key) in keys {
            if let Some(action) = self.editor_action((layer, key))? {
                bindings.push((layer, key, action));
            }
        }
        let leds = (0..MAX_LAYERS)
            .filter_map(|layer| {
                let i = layer as usize;
                self.leds[i].filter(|mode| self.leds_written[i] != Some(*mode)).map(|mode| (layer, mode))
            })
            .collect();
        Ok(Mapping { layout: None, bindings, leds })
    }

    fn prepare_write(&mut self) {
        let (Some(connection), Some(on_keyboard)) = (&self.connection, self.on_keyboard()) else {
            return;
        };
        let plan = self.mapping().and_then(|mapping| sync::plan(&mapping, connection.layout, Some(&on_keyboard)));
        match plan {
            Ok(plan) if plan.packets.is_empty() => self.status = Some(Status::Info("キーボードと同じなので、書き込むものはありません。".into())),
            Ok(plan) => self.pending = Some(plan),
            Err(e) => self.status = Some(Status::Error(format!("{e:#}"))),
        }
    }

    fn write(&mut self, plan: Plan) {
        let Some(connection) = &mut self.connection else { return };
        let result = (|| -> Result<()> {
            connection.keyboard.send(&plan.packets)?;
            connection.on_keyboard = sync::read_all(&connection.keyboard, connection.layout)?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.leds_written = self.leds;
                self.delays_written = self.delays.clone();
                let saved = self.save();
                self.status = Some(match saved {
                    Ok(()) => Status::Info(format!("{} 件を書き込みました。", plan.changes.len())),
                    Err(e) => Status::Error(format!("書き込みましたが、設定を保存できませんでした: {e:#}")),
                });
            }
            Err(e) => self.status = Some(Status::Error(format!("書き込めませんでした: {e:#}"))),
        }
    }

    /// Saves what the keyboard now has, with the LED settings written, so they can be shown next time.
    fn save(&self) -> Result<()> {
        let (Some(connection), Some(on_keyboard)) = (&self.connection, self.on_keyboard()) else {
            return Ok(());
        };
        let layers: Vec<Vec<_>> = (0..MAX_LAYERS)
            .map(|layer| {
                let mut keys: Vec<_> = on_keyboard
                    .iter()
                    .filter(|((l, _), _)| *l == layer)
                    .map(|((_, key), action)| (*key, action.clone()))
                    .collect();
                keys.sort_by_key(|(key, _)| key_order(*key));
                keys
            })
            .collect();
        let path = saved_path()?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        write_mapping_file(&path, connection.layout, &layers, &self.leds_written)
    }

    fn changed_count(&self) -> usize {
        let on_keyboard = self.on_keyboard();
        if on_keyboard.is_none() {
            return 0;
        }
        let keys = self.texts.keys().filter(|at| self.is_changed(**at, on_keyboard.as_ref())).count();
        let leds = (0..MAX_LAYERS as usize)
            .filter(|&i| self.leds[i].is_some() && self.leds[i] != self.leds_written[i])
            .count();
        keys + leds
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.recording {
            self.take_recorded_key(ui);
        }

        egui::Panel::top("device").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                match &self.connection {
                    Some(c) => {
                        ui.label(RichText::new(format!("接続中: {}", c.name)).strong());
                        ui.label(format!("キー {} 個、ノブ {} 個", c.layout.keys, c.layout.knobs));
                    }
                    None => {
                        ui.label(RichText::new("キーボードが見つかりません").strong());
                        ui.label("USB ケーブルでつないでから、もう一度読み込んでください。");
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button("キーボードから読み込む")
                        .on_hover_text("編集中の内容は、キーボードの今の割り当てで置き換わります。")
                        .clicked()
                    {
                        self.connect();
                    }
                    if ui
                        .add_enabled(self.layout.is_some(), egui::Button::new("ファイルに保存…"))
                        .on_hover_text("編集中の割り当てと LED を、割り当てファイルに保存します。")
                        .clicked()
                    {
                        self.save_file();
                    }
                    if ui
                        .button("ファイルを開く…")
                        .on_hover_text("割り当てファイルの内容を編集中の割り当てに入れます。書き込むまでキーボードは変わりません。")
                        .clicked()
                    {
                        self.open_file();
                    }
                });
            });
            ui.add_space(6.0);
        });

        egui::Panel::bottom("actions").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let changed = self.changed_count();
                let can_write = self.connection.is_some() && changed > 0;
                if ui.add_enabled(can_write, egui::Button::new(RichText::new("書き込む").strong())).clicked() {
                    self.prepare_write();
                }
                if changed > 0 {
                    ui.label(format!("書き込んでいない変更: {changed} 件"));
                }
                match &self.status {
                    Some(Status::Info(text)) => {
                        ui.label(text);
                    }
                    Some(Status::Error(text)) => {
                        ui.colored_label(ui.visuals().error_fg_color, text);
                    }
                    None => {}
                }
            });
            ui.add_space(6.0);
        });

        egui::Panel::right("editor").default_size(310.0).resizable(true).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(8.0);
                self.binding_editor(ui);
                ui.add_space(16.0);
                ui.separator();
                self.led_editor(ui);
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for layer in 0..MAX_LAYERS {
                    ui.selectable_value(&mut self.layer, layer, format!("レイヤー {}", layer + 1));
                }
            });
            ui.add_space(12.0);
            egui::ScrollArea::both().show(ui, |ui| match self.layout {
                Some(layout) => self.keyboard_view(ui, layout),
                None => {
                    ui.label("キーボードをつなぐと、ここにキーとノブが表示されます。");
                }
            });
        });

        if let Some(plan) = self.pending.take() {
            self.confirm_dialog(ui.ctx(), plan);
        }
    }
}

impl App {
    fn keyboard_view(&mut self, ui: &mut egui::Ui, layout: Layout) {
        let (rows, cols) = grid(layout.keys);
        let on_keyboard = self.on_keyboard();
        let mut clicked = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                for knob in 0..layout.knobs {
                    ui.group(|ui| {
                        ui.label(format!("ノブ {}", knob + 1));
                        for (action, name) in [(KnobAction::RotateCcw, "左回転"), (KnobAction::Press, "押す"), (KnobAction::RotateCw, "右回転")] {
                            let key = Key::Knob(knob, action);
                            let text = self.texts.get(&(self.layer, key)).map(String::as_str).unwrap_or_default();
                            let changed = self.is_changed((self.layer, key), on_keyboard.as_ref());
                            let label = format!("{name}\n{}", shown(text));
                            if key_button(ui, &label, self.selected == key, changed, egui::vec2(124.0, 44.0)).clicked() {
                                clicked = Some(key);
                            }
                        }
                    });
                    ui.add_space(8.0);
                }
            });
            ui.add_space(12.0);
            egui::Grid::new("keys").spacing([8.0, 8.0]).show(ui, |ui| {
                for row in 0..rows {
                    for col in 0..cols {
                        let n = row * cols + col;
                        if n >= layout.keys {
                            break;
                        }
                        let key = Key::Button(n);
                        let text = self.texts.get(&(self.layer, key)).map(String::as_str).unwrap_or_default();
                        let changed = self.is_changed((self.layer, key), on_keyboard.as_ref());
                        let label = format!("{}\n{}", n + 1, shown(text));
                        if key_button(ui, &label, self.selected == key, changed, egui::vec2(100.0, 68.0)).clicked() {
                            clicked = Some(key);
                        }
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(key) = clicked {
            self.select(key);
        }
        ui.add_space(12.0);
        ui.weak("枠が黄色のキーは、まだキーボードに書き込んでいない変更です。");
    }

    fn select(&mut self, key: Key) {
        self.selected = key;
        self.recording = false;
    }

    fn binding_editor(&mut self, ui: &mut egui::Ui) {
        let at = (self.layer, self.selected);
        ui.heading(format!("レイヤー {}、{}", self.layer + 1, key_label(self.selected)));
        ui.add_space(6.0);
        let text = self.texts.entry(at).or_default();
        if self.recording {
            ui.label(RichText::new("記録したいキーを押してください…").strong());
        } else {
            ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text("例: Ctrl+C、F13、MediaPlayPause")
                    .desired_width(f32::INFINITY),
            );
        }
        ui.horizontal(|ui| {
            let record = if self.recording { "記録をやめる" } else { "キーを押して記録" };
            if ui.button(record).clicked() {
                self.recording = !self.recording;
            }
            if ui
                .button("空にする")
                .on_hover_text("空のキーは書き込まず、キーボードの今の割り当てを残します。")
                .clicked()
            {
                text.clear();
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (group, names) in PRESETS {
                egui::ComboBox::from_id_salt(group).selected_text(*group).show_ui(ui, |ui| {
                    for name in *names {
                        if ui.selectable_label(false, *name).clicked() {
                            *text = name.to_string();
                        }
                    }
                });
            }
        });
        ui.add_space(6.0);
        if let Ok(Some(Action::Keys { chords, .. })) = parse_text(text)
            && chords.len() > 1
        {
            let delay = self.delays.entry(at).or_insert(0);
            ui.horizontal(|ui| {
                ui.label("キーとキーの間隔");
                ui.add(egui::DragValue::new(delay).range(0..=6000).speed(10).suffix(" ms"));
            });
            ui.weak("間隔はキーボードから読み出せないので、最後にこのアプリで書き込んだ値を表示しています。");
            ui.add_space(6.0);
        }
        match self.editor_action(at) {
            Ok(Some(action)) => {
                ui.label(format!("送る内容: {action}"));
                if uses_extended_function_key(&action) {
                    ui.add_space(4.0);
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "F13〜F24 は Bluetooth でつないでいるときには届きません。無線でも使うなら、Ctrl+Alt+Shift+F1 のような組み合わせにしてください。",
                    );
                }
            }
            Ok(None) => {
                ui.weak("空のときは書き込みません。");
            }
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e.root_cause().to_string());
            }
        }
        ui.add_space(6.0);
        ui.weak("キーを順に押すときは、スペースで区切ります (例: Ctrl+A Ctrl+C)。名前のないキーは HID8A のように 16 進で書けます。");
    }

    fn led_editor(&mut self, ui: &mut egui::Ui) {
        let i = self.layer as usize;
        ui.heading(format!("レイヤー {} の LED", self.layer + 1));
        ui.add_space(6.0);
        let mut set = self.leds[i].is_some();
        ui.checkbox(&mut set, "このレイヤーの LED を設定する");
        match (set, self.leds[i]) {
            (true, None) => self.leds[i] = Some(LedMode { mode: 1, color: 6 }),
            (false, Some(_)) => self.leds[i] = None,
            _ => {}
        }
        if let Some(led) = &mut self.leds[i] {
            egui::ComboBox::from_id_salt("led mode")
                .selected_text(LED_MODE_NAMES.get(led.mode as usize).copied().unwrap_or("その他"))
                .show_ui(ui, |ui| {
                    for (mode, name) in (0u8..).zip(LED_MODE_NAMES) {
                        ui.selectable_value(&mut led.mode, mode, name);
                    }
                });
            ui.add_enabled_ui(led.mode != 0, |ui| {
                egui::ComboBox::from_id_salt("led color")
                    .selected_text(LED_COLOR_NAMES[led.color as usize])
                    .show_ui(ui, |ui| {
                        for (color, name) in (0u8..).zip(LED_COLOR_NAMES) {
                            ui.selectable_value(&mut led.color, color, name);
                        }
                    });
            });
        }
        ui.add_space(6.0);
        ui.weak("LED の設定はキーボードから読み出せないので、最後にこのアプリで書き込んだ設定を表示しています。Bluetooth でつないでいるときは光りません。");
        debug_assert_eq!(LED_COLOR_NAMES.len(), LED_COLORS.len());
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context, plan: Plan) {
        let mut decision = None;
        egui::Modal::new(egui::Id::unique("confirm write")).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.heading("キーボードに書き込みますか？");
            ui.add_space(6.0);
            ui.label(format!("次の {} 件を書き込みます。", plan.changes.len()));
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for change in &plan.changes {
                    ui.monospace(change);
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(RichText::new("書き込む").strong()).clicked() {
                    decision = Some(true);
                }
                if ui.button("やめる").clicked() {
                    decision = Some(false);
                }
            });
        });
        match decision {
            Some(true) => self.write(plan),
            Some(false) => {}
            None => self.pending = Some(plan),
        }
    }

    fn take_recorded_key(&mut self, ui: &egui::Ui) {
        let recorded = ui.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => recorded_text(*key, *modifiers),
                _ => None,
            })
        });
        if let Some(text) = recorded {
            self.texts.insert((self.layer, self.selected), text);
            self.recording = false;
        }
    }
}

fn key_button(ui: &mut egui::Ui, label: &str, selected: bool, changed: bool, size: egui::Vec2) -> egui::Response {
    let mut button = egui::Button::new(label).selected(selected).min_size(size);
    if changed {
        button = button.stroke(egui::Stroke::new(2.0, Color32::from_rgb(0xE0, 0xB0, 0x20)));
    }
    ui.add(button)
}

/// Writes a mapping file of `layers`, each listing its keys and knob actions with what they send, and the LED settings.
fn write_mapping_file(path: &std::path::Path, layout: Layout, layers: &[Vec<(Key, Option<Action>)>], leds: &[Option<LedMode>]) -> Result<()> {
    let mut file = config::file_from_keyboard(layout, layers);
    for (layer, led) in file.layers.iter_mut().zip(leds) {
        layer.led = led.map(|mode| mode.to_string());
    }
    std::fs::write(path, serde_json::to_string_pretty(&file)? + "\n").with_context(|| format!("write {}", path.display()))
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

fn saved_path() -> Result<PathBuf> {
    let appdata = std::env::var_os("APPDATA").context("APPDATA is not set")?;
    Ok(PathBuf::from(appdata).join("OpenMiniKeyboardManager").join("mapping.json"))
}

/// Rows and columns to draw the keys in. Known models are wider than tall; others fill rows of four.
fn grid(keys: u8) -> (u8, u8) {
    match keys {
        1..=5 => (1, keys),
        6 => (2, 3),
        9 => (3, 3),
        12 => (3, 4),
        15 => (3, 5),
        16 => (4, 4),
        _ => (keys.div_ceil(4), 4),
    }
}

fn key_order(key: Key) -> (u8, u8) {
    match key {
        Key::Button(n) => (0, n),
        Key::Knob(n, action) => (1, n * 3 + action as u8),
    }
}

fn key_label(key: Key) -> String {
    match key {
        Key::Button(n) => format!("キー {}", n + 1),
        Key::Knob(n, KnobAction::RotateCcw) => format!("ノブ {} 左回転", n + 1),
        Key::Knob(n, KnobAction::Press) => format!("ノブ {} 押す", n + 1),
        Key::Knob(n, KnobAction::RotateCw) => format!("ノブ {} 右回転", n + 1),
    }
}

fn shown(text: &str) -> &str {
    if text.trim().is_empty() { "なし" } else { text }
}

/// The text the editor shows for an action. Sequences are separated by spaces; a delay between keys is not shown.
fn action_text(action: &Action) -> String {
    match action {
        Action::Keys { chords, .. } => chords.iter().map(ToString::to_string).collect::<Vec<_>>().join(" "),
        _ => action.to_string(),
    }
}

/// Reads the editor's text: empty is `None`, one combination is a single action, several separated by spaces are a sequence.
fn parse_text(text: &str) -> Result<Option<Action>> {
    let items: Vec<_> = text.split_whitespace().collect();
    match items.as_slice() {
        [] => Ok(None),
        [one] => Action::parse(one).map(Some),
        many => Action::parse_sequence(many, 0).map(Some),
    }
}

fn uses_extended_function_key(action: &Action) -> bool {
    matches!(action, Action::Keys { chords, .. } if chords.iter().any(|c| (0x68..=0x73).contains(&c.usage)))
}

/// The text for a key pressed while recording, with the modifiers held. The Windows key cannot be seen here, so it is never part of the text.
fn recorded_text(key: egui::Key, modifiers: egui::Modifiers) -> Option<String> {
    use egui::Key as K;
    let name = match key {
        K::ArrowUp => "Up",
        K::ArrowDown => "Down",
        K::ArrowLeft => "Left",
        K::ArrowRight => "Right",
        K::Escape | K::Tab | K::Backspace | K::Enter | K::Space | K::Insert | K::Delete | K::Home | K::End | K::PageUp | K::PageDown => key.name(),
        K::Minus => "-",
        K::Equals => "=",
        K::OpenBracket => "[",
        K::CloseBracket => "]",
        K::Backslash => "\\",
        K::Semicolon => ";",
        K::Quote => "'",
        K::Backtick => "`",
        K::Comma => ",",
        K::Period => ".",
        K::Slash => "/",
        K::MediaPlayPause => return Some("MediaPlayPause".into()),
        K::MediaTrackNext => return Some("MediaNext".into()),
        K::MediaTrackPrevious => return Some("MediaPrevious".into()),
        K::MediaStop => return Some("MediaStop".into()),
        K::AudioVolumeMute => return Some("VolumeMute".into()),
        K::AudioVolumeDown => return Some("VolumeDown".into()),
        K::AudioVolumeUp => return Some("VolumeUp".into()),
        _ => {
            let name = key.name();
            let usable = name.len() == 1 && name.chars().all(|c| c.is_ascii_alphanumeric());
            let function = name.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=24).contains(&n));
            if !usable && !function {
                return None;
            }
            name
        }
    };
    let mut text = String::new();
    for (held, modifier) in [(modifiers.ctrl, "Ctrl"), (modifiers.alt, "Alt"), (modifiers.shift, "Shift")] {
        if held {
            text.push_str(modifier);
            text.push('+');
        }
    }
    text.push_str(name);
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_text_reads_back_as_the_same_action() {
        for text in ["Ctrl+Shift+Q", "F13", "Ctrl+A Ctrl+C B", "MediaPlayPause", "Alt+WheelUp", "Ctrl"] {
            let action = parse_text(text).unwrap().unwrap();
            assert_eq!(action_text(&action), text);
        }
        assert_eq!(parse_text("   ").unwrap(), None);
        assert!(parse_text("Ctrl+Nope").is_err());
    }

    #[test]
    fn recorded_keys_use_the_names_the_parser_reads() {
        let ctrl_shift = egui::Modifiers {
            ctrl: true,
            shift: true,
            ..Default::default()
        };
        let cases = [
            (egui::Key::A, egui::Modifiers::NONE, Some("A")),
            (egui::Key::Num7, egui::Modifiers::NONE, Some("7")),
            (egui::Key::F13, egui::Modifiers::NONE, Some("F13")),
            (egui::Key::ArrowUp, ctrl_shift, Some("Ctrl+Shift+Up")),
            (egui::Key::Slash, egui::Modifiers::CTRL, Some("Ctrl+/")),
            (egui::Key::AudioVolumeUp, egui::Modifiers::CTRL, Some("VolumeUp")),
            (egui::Key::F25, egui::Modifiers::NONE, None),
            (egui::Key::Copy, egui::Modifiers::NONE, None),
        ];
        for (key, modifiers, expected) in cases {
            let text = recorded_text(key, modifiers);
            assert_eq!(text.as_deref(), expected, "{key:?}");
            if let Some(text) = text {
                assert!(Action::parse(&text).is_ok(), "{text}");
            }
        }
    }

    #[test]
    fn unchanged_keys_are_not_marked() {
        let at = (0, Key::Button(0));
        let mut on_keyboard = KeyboardState::new();
        on_keyboard.insert(at, Some(Action::parse("Ctrl+C").unwrap()));
        let mut app = App::empty();
        for (text, changed) in [("Ctrl+C", false), ("", false), ("Ctrl+V", true), ("Nope", true)] {
            app.texts.insert(at, text.into());
            assert_eq!(app.is_changed(at, Some(&on_keyboard)), changed, "{text:?}");
        }
        on_keyboard.insert(at, None);
        app.texts.insert(at, "Ctrl+C".into());
        assert!(app.is_changed(at, Some(&on_keyboard)));
    }

    #[test]
    fn a_sequence_differs_when_its_delay_does() {
        let at = (1, Key::Button(2));
        let mut on_keyboard = KeyboardState::new();
        on_keyboard.insert(at, Some(Action::parse_sequence(&["A", "B"], 100).unwrap()));
        let mut app = App::empty();
        app.texts.insert(at, "A B".into());
        app.delays.insert(at, 100);
        assert!(!app.is_changed(at, Some(&on_keyboard)));
        app.delays.insert(at, 200);
        assert!(app.is_changed(at, Some(&on_keyboard)));
        // A single key has no gap to wait in, so a delay left over from a sequence is dropped.
        app.texts.insert(at, "A".into());
        assert_eq!(app.editor_action(at).unwrap(), Some(Action::parse("A").unwrap()));
    }

    #[test]
    fn known_layouts_are_wider_than_tall() {
        assert_eq!(grid(12), (3, 4));
        assert_eq!(grid(3), (1, 3));
        assert_eq!(grid(21), (6, 4));
    }
}
