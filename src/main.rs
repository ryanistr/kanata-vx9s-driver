// VX9S Standalone — native desktop GUI (eframe/egui) over the lib codec.
#![cfg(any(windows, target_os = "linux"))]
#![cfg_attr(windows, windows_subsystem = "windows")]

mod horizon;
mod icons;
mod platform;

use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;
use vx9s_standalone::{decode, defaults, encode_with_macros, packet, validate, Blocks, Profile, Store};

const NAMES: [&str; 7] = ["", "Left Click", "Middle Click", "Right Click", "Backward", "Forward", "DPI Loop"];
const MODES: [&str; 14] = [
    "DPI Breathing Effect", "Cycle Breathing Effect", "Light On", "Flowing Water Effect",
    "Mono Water Effect", "Comet Streak", "Neon", "Ambilight", "Flicker", "Star Trek",
    "Ripple", "Enraptured", "Button Response", "LED Off",
];
const EXTENDED: &[(i32, &str)] = &[
    (12, "Show Desktop"), (13, "Double Click"), (14, "Rapid Fire"), (15, "LED Loop"),
    (16, "DPI +"), (17, "DPI -"), (18, "Fn"), (19, "Office"), (20, "Game I"), (21, "Game II"), (22, "Game III"),
    (23, "Browser"), (24, "Media Player"), (25, "Mail"), (26, "Volume Up"), (27, "Volume Down"),
    (28, "Previous Track"), (29, "Next Track"), (30, "Mute"), (31, "Play/Pause"), (32, "Calculator"),
    (33, "Copy"), (34, "Paste"), (35, "My Computer"), (36, "Undo"), (37, "Lock PC"),
    (38, "Close Window"), (39, "Select All"), (40, "Search"),
];
const SLOTS_HERE: [usize; 6] = [0, 2, 1, 5, 4, 3];
fn key_label(v: i32) -> String {
    if v >= 4096 {
        let mods = (v >> 8) & 15;
        let vk = (v & 0xff) as u8;
        let mut parts: Vec<String> = ["Ctrl", "Shift", "Alt", "Win"]
            .iter().enumerate().filter(|(b, _)| (mods >> b) & 1 == 1).map(|(_, n)| n.to_string()).collect();
        parts.push(shortcut_name(vk));
        return parts.join("+");
    }
    if (1..=6).contains(&v) {
        return NAMES[v as usize].to_string();
    }
    EXTENDED.iter().find(|(c, _)| *c == v).map(|(_, n)| n.to_string()).unwrap_or_else(|| format!("Custom ({v})"))
}

fn data_dir() -> PathBuf {
    platform::data_dir()
}

// ---------- HID transport ----------
fn open_mouse() -> Result<hidapi::HidDevice> {
    let api = hidapi::HidApi::new()?;
    let mut found = None;
    for info in api.device_list() {
        if info.vendor_id() == 0x30fa && info.product_id() == 0x1040
            && info.usage_page() == 0xff01 && info.usage() == 1 && info.interface_number() == 1 {
            if found.is_some() { bail!("Connect one VX9S"); }
            found = Some(info.path().to_owned());
        }
    }
    let path = found.context("Connect one VX9S")?;
    api.open_path(&path).map_err(|e| anyhow::anyhow!("{e:?}"))
}

fn read_block(dev: &hidapi::HidDevice, address: u16) -> Result<[u8; 8]> {
    let mut out = [0u8; 8];
    for i in 0..8u8 {
        dev.send_feature_report(&packet(5, i, address, 0, 7))?;
        std::thread::sleep(Duration::from_millis(4));
        let mut buf = [7u8; 8];
        dev.get_feature_report(&mut buf)?;
        out[i as usize] = buf[1];
    }
    dev.send_feature_report(&packet(0, 0, 0, 0, 0))?;
    Ok(out)
}

const TERMINATOR: [u8; 8] = [1, 0, 0x9b, 4, 0x7f, 0, 0x14, 4];

fn snapshot(dev: &hidapi::HidDevice) -> Result<Blocks> {
    // First block read after opening the device can return zeros; warm up
    // (mirrors the Python reference) and retry once on any failure.
    let _ = read_block(dev, 8);
    match snapshot_inner(dev) {
        Ok(blocks) => Ok(blocks),
        Err(e) => {
            let _ = read_block(dev, 8);
            snapshot_inner(dev).map_err(|_| e)
        }
    }
}

fn snapshot_inner(dev: &hidapi::HidDevice) -> Result<Blocks> {
    let mut out = Blocks::new();
    let mut addrs: Vec<u16> = vec![8, 16, 24, 32, 40, 48, 56, 104, 110, 112, 120, 127];
    addrs.extend((152..720).step_by(8));
    for a in addrs {
        out.insert(a, read_block(dev, a)?);
    }
    let end = 1024 + out[&352][3] as u16;
    if end % 8 != 0 { bail!("Invalid action table length"); }
    for addr in (1024..=end.max(1072)).step_by(8) {
        out.insert(addr, read_block(dev, addr)?);
    }
    if out[&end] != TERMINATOR { bail!("Invalid action table terminator"); }
    Ok(out)
}

fn block_packets(address: u16, data: &[u8; 8]) -> Vec<[u8; 8]> {
    let last = (data.len() - 1) as u8;
    let mut v: Vec<[u8; 8]> = data.iter().enumerate().map(|(i, b)| packet(3, i as u8, address, *b, last)).collect();
    v.push(packet(9, 0, address, 0, last));
    v.push(packet(0, 0, address, 0, 0));
    v
}

fn send(dev: &hidapi::HidDevice, report: &[u8; 8]) -> Result<()> {
    dev.send_feature_report(report)?;
    std::thread::sleep(Duration::from_millis(4));
    Ok(())
}

fn commit(dev: &hidapi::HidDevice, blocks: &Blocks) -> Result<()> {
    for (addr, data) in blocks.iter() {
        for report in block_packets(*addr, data) {
            send(dev, &report)?;
        }
    }
    send(dev, &packet(16, 0, 0, 0, 0))?;
    std::thread::sleep(Duration::from_millis(25));
    send(dev, &packet(0, 0, 0, 0, 0))?;
    std::thread::sleep(Duration::from_millis(120));
    Ok(())
}

fn same(a: &Blocks, b: &Blocks) -> bool {
    let zero = [0u8; 8];
    a.keys().chain(b.keys()).all(|k| a.get(k).unwrap_or(&zero) == b.get(k).unwrap_or(&zero))
}

fn apply_direct(expected: Blocks, changes: &Profile,
                macro_events: &vx9s_standalone::MacroMap) -> Result<Blocks> {
    let dev = open_mouse()?;
    // Fast path: verify only key blocks against the cached snapshot instead of
    // re-reading the whole device (two full snapshots took ~7 s).
    let mut check_addrs: Vec<u16> = vec![8, 16, 24, 32, 40, 48, 56, 104, 110, 112, 120, 127, 352];
    check_addrs.extend((160..224).step_by(8));
    for a in &check_addrs {
        if let Some(exp) = expected.get(a) {
            if &read_block(&dev, *a)? != exp {
                bail!("Device settings changed. Reload before applying.");
            }
        }
    }
    let target = encode_with_macros(&expected, changes, macro_events)?;
    let dirty: Blocks = target.iter()
        .filter(|(a, b)| **b != expected.get(a).copied().unwrap_or([0; 8]))
        .map(|(a, b)| (*a, *b)).collect();
    if dirty.is_empty() {
        return Ok(expected);
    }
    let result = (|| -> Result<()> {
        commit(&dev, &dirty)?;
        // Read back only the blocks we wrote (plus the stream terminator).
        let mut verify_addrs: Vec<u16> = dirty.keys().copied().collect();
        let end = 1024 + target[&352][3] as u16;
        if end % 8 == 0 && !verify_addrs.contains(&end) { verify_addrs.push(end); }
        for a in verify_addrs {
            let want = target.get(&a).copied().unwrap_or([0; 8]);
            if read_block(&dev, a)? != want {
                bail!("Device readback mismatch at {a}");
            }
        }
        Ok(())
    })();
    if let Err(e) = result {
        let rollback: Blocks = dirty.keys().filter_map(|a| expected.get(a).map(|b| (*a, *b))).collect();
        commit(&dev, &rollback)?;
        for (a, want) in &rollback {
            if &read_block(&dev, *a)? != want {
                bail!("Restore failed; reapply the vendor profile");
            }
        }
        return Err(e);
    }
    Ok(target)
}

// ---------- Macro DAT files ----------
use vx9s_standalone::library::{Edit, Library, MacroRec, macro_name, shortcut_name, readable_group};
use vx9s_standalone::events::{self, Event, DPI_VALUES, LED_BASE, LED_PRESETS, LedProgram};
use icons::Icon;
fn rec_events(record: &[u8]) -> Vec<[u8; 8]> {
    let count = record.get(63).copied().unwrap_or(0) as usize;
    (0..count.min(255))
        .map(|i| {
            let mut e = [0u8; 8];
            if let Some(s) = record.get(81 + i * 8..89 + i * 8) { e.copy_from_slice(s); }
            e
        })
        .collect()
}
fn rec_set_events(record: &mut [u8], events: &[[u8; 8]]) {
    events::update_counts(record, events);
    record[63] = events.len().min(255) as u8;
    record[81..81 + 255 * 8].fill(0);
    for (i, e) in events.iter().enumerate().take(255) {
        record[81 + i * 8..89 + i * 8].copy_from_slice(e);
    }
}
fn read_dat(path: &std::path::Path) -> Result<Vec<Vec<u8>>> {
    let text = std::fs::read_to_string(path)?;
    let mut rows = Vec::new();
    for line in text.lines() {
        let Some((key, digits)) = line.split_once('=') else { continue };
        let Ok(index) = key.parse::<usize>() else { continue };
        if index != rows.len() || digits.len() != 7863 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            bail!("Invalid DAT record");
        }
        rows.push(digits.as_bytes().chunks_exact(3)
            .map(|c| std::str::from_utf8(c).unwrap().parse::<u8>()).collect::<Result<Vec<_>, _>>()?);
    }
    if rows.is_empty() { bail!("No readable macro records"); }
    Ok(rows)
}
fn load_macros(folder: &std::path::Path) -> Vec<MacroRec> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(folder) {
        let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "dat")).collect();
        files.sort();
        for f in files {
            if let Ok(rows) = read_dat(&f) {
                let group = f.file_stem().unwrap_or_default().to_string_lossy();
                out.extend(rows.into_iter().map(|record| MacroRec { group: group.to_string(), record }));
            }
        }
    }
    if out.is_empty() {
        out.push(MacroRec::blank("Custom"));
    }
    out
}
const DELAY_EDITOR: u8 = 16;
use vx9s_standalone::{device_channel, display_channel};
fn event_icon(e: &[u8; 8]) -> Icon {
    match (e[0], e[1]) {
        (_, 0) => Icon::Delay,
        (_, 246) => Icon::Move,
        (_, 248) => Icon::Dpi,
        (_, 249) => Icon::Led,
        (_, 240) => Icon::LeftClick,
        (_, 241) => Icon::RightClick,
        (_, 242) => Icon::MiddleClick,
        _ => Icon::Key,
    }
}

fn describe_event(e: &[u8; 8]) -> String {
    let ms = u16::from_le_bytes([e[6], e[7]]);
    match e[1] {
        0 => return format!("Wait {ms} ms"),
        246 => {
            let (x,y) = events::coordinates(e);
            return format!("XY {x}, {y} · {ms} ms");
        }
        248 if e[0] == 10 => return format!("Reset DPI · {ms} ms"),
        248 => return format!("DPI {} · {ms} ms", DPI_VALUES.get(e[2].wrapping_sub(1) as usize).copied().unwrap_or(0)),
        249 => return format!("LED {} · {ms} ms", e[0].saturating_sub(12)),
        _ => {}
    }
    let key = match e[1] {
        240 => "Left Click".to_string(),
        241 => "Right Click".to_string(),
        242 => "Middle Click".to_string(),
        48..=57 | 65..=90 => (*e.get(1).unwrap_or(&0) as char).to_string(),
        k => format!("VK {k:02X}"),
    };
    let dir = if e[0] == 1 { "Down" } else if e[0] == 2 { "Up" } else { "?" };
    format!("{dir}  {key}   {} ms", u16::from_le_bytes([e[6], e[7]]))
}
fn vk_from_key(key: egui::Key) -> Option<i32> {
    use egui::Key::*;
    Some(match key {
        A => 0x41, B => 0x42, C => 0x43, D => 0x44, E => 0x45, F => 0x46, G => 0x47, H => 0x48,
        I => 0x49, J => 0x4A, K => 0x4B, L => 0x4C, M => 0x4D, N => 0x4E, O => 0x4F, P => 0x50,
        Q => 0x51, R => 0x52, S => 0x53, T => 0x54, U => 0x55, V => 0x56, W => 0x57, X => 0x58,
        Y => 0x59, Z => 0x5A,
        Num0 => 0x30, Num1 => 0x31, Num2 => 0x32, Num3 => 0x33, Num4 => 0x34,
        Num5 => 0x35, Num6 => 0x36, Num7 => 0x37, Num8 => 0x38, Num9 => 0x39,
        F1 => 0x70, F2 => 0x71, F3 => 0x72, F4 => 0x73, F5 => 0x74, F6 => 0x75,
        F7 => 0x76, F8 => 0x77, F9 => 0x78, F10 => 0x79, F11 => 0x7A, F12 => 0x7B,
        Escape => 0x1B, Enter => 0x0D, Space => 0x20, Backspace => 0x08, Tab => 0x09,
        ArrowUp => 0x26, ArrowDown => 0x28, ArrowLeft => 0x25, ArrowRight => 0x27,
        _ => return None,
    })
}

// ---------- App ----------
enum Pending { Reload, Apply }
enum Backups { Menu, Confirm(Library) }
struct App {
    backups: Option<Backups>,
    store: Store,
    p: Profile,
    index: usize,
    tab: usize,
    stage: usize,
    raw: Option<Blocks>,
    notice: String,
    busy: bool,
    rx: Option<Receiver<(Pending, Result<Blocks, String>)>>,
    art: horizon::Art,
    boot: Option<std::time::Instant>,
    open_menu: Option<String>,
    macros: Vec<MacroRec>,
    macro_sel: usize,
    group_dialog: Option<(Edit, usize, String)>,
    recording: bool,
    recording_saved: bool,
    shortcut_for: Option<usize>,
    shortcut_key: String,
    shortcut_mods: [bool; 4],
    insert_for: Option<usize>,
    event_row: Option<usize>,
    event_action: u8,
    motion: (i16, i16),
    dpi_code: u8,
    led_params: LedProgram,
    event_position: u8,
    insert_key: String,
    insert_delay: String,
    color_for: Option<(String, usize)>,
    color_val: egui::Color32,
}

fn load_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> egui::TextureHandle {
    let img = image::load_from_memory(bytes).expect("skin image").to_rgba8();
    let (w, h) = img.dimensions();
    let color = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    ctx.load_texture(name, color, egui::TextureOptions::default())
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        let art = horizon::Art::new(ctx);
        let dir = data_dir();
        let mut library = Library { store: Store::default(), macros: Vec::new() };
        if let Ok(text) = std::fs::read_to_string(dir.join("profiles.json")) {
            if let Ok(mut saved) = serde_json::from_str::<Library>(&text) {
                for profile in &mut saved.store.profiles {
                    for (k, v) in defaults() { profile.entry(k).or_insert(v); }
                }
                if saved.store.active < 4 && saved.store.profiles.iter().all(|p| validate(p).is_ok())
                    && saved.macros.iter().all(|m| m.record.len() == 2621) {
                    library = saved;
                }
            }
        }
        let Library { store, mut macros } = library;
        let active = store.active;
        let p = store.profiles[active].clone();
        if macros.is_empty() { macros = load_macros(&dir.join("macros")); }
        let mut app = App {
            backups: None,
            store, p, index: active,
            tab: std::env::var("VX9S_TAB").ok().and_then(|v| v.parse::<usize>().ok()).map(|v| v.min(3)).unwrap_or(0),
            stage: 0, raw: None,
            notice: String::new(), busy: false, rx: None,
            art, boot: Some(std::time::Instant::now()), open_menu: None, macros, macro_sel: 0, group_dialog: None,
            recording: false, recording_saved: false, shortcut_for: None, shortcut_key: String::new(),
            event_row: None, event_action: 0, event_position: 0,
            motion: (0,0), dpi_code: 1, led_params: LedProgram::parse(LED_PRESETS[0]).unwrap(),
            shortcut_mods: [false; 4], insert_for: None, insert_key: String::new(), insert_delay: "50".into(),
            color_for: None, color_val: egui::Color32::WHITE,
        };
        app.stage = app.p["DPI_LEVEL"] as usize;
        app.start_reload();
        app
    }

    fn persist(&self) -> Result<()> {
        self.library().save(&data_dir())
    }

    fn start_reload(&mut self) {
        self.notice = "Reading mouse settings…".into();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.busy = true;
        std::thread::spawn(move || {
            let r = (|| -> Result<Blocks, String> {
                let dev = open_mouse().map_err(|e| e.to_string())?;
                snapshot(&dev).map_err(|e| e.to_string())
            })();
            let _ = tx.send((Pending::Reload, r));
        });
    }

    fn reload_done(&mut self, result: Result<Blocks, String>) {
        self.busy = false;
        match result {
            Ok(raw) => {
                let mut values = self.p.clone();
                if decode(&raw, &mut values).is_ok() {
                    if let Some((dpi, wheel)) = platform::pointer_settings() {
                        values.insert("DPI_SPEED".into(), dpi);
                        values.insert("WHEEL_SPEED".into(), wheel);
                    }
                    if validate(&values).is_ok() {
                        self.p = values;
                        self.store.profiles[self.index] = self.p.clone();
                        self.raw = Some(raw);
                        self.stage = self.p["DPI_LEVEL"] as usize;
                        self.notice = String::new();
                        return;
                    }
                }
                self.notice = "Could not decode device settings · Click USB to retry".into();
            }
            Err(e) => {
                self.raw = None;
                self.notice = format!("{e} · Click USB to reconnect");
            }
        }
    }

    fn reset_profile(&mut self) {
        self.p = defaults();
        self.stage = self.p["DPI_LEVEL"] as usize;
        self.notice.clear();
    }

    fn start_apply(&mut self) {
        let Some(raw) = self.raw.clone() else {
            self.notice = "Mouse not detected · Please plug in the VX9S mouse, then click Reconnect USB.".into();
            return;
        };
        if let Err(e) = validate(&self.p) {
            self.notice = e.to_string();
            return;
        }
        let old = self.store.profiles[self.store.active].clone();
        let new = self.p.clone();
        let mut macro_events: vx9s_standalone::MacroMap = BTreeMap::new();
        for i in 0..6 {
            if new[&format!("K{i}")] == 9 {
                let idx = new[&format!("MACRO{i}")] as usize;
                if idx >= self.macros.len() {
                    self.notice = "Macro assignment not found in local macro library".into();
                    return;
                }
                let rec = &self.macros[idx].record;
                let events = match rec_events(rec).into_iter().map(|e| Event::read(rec, e)).collect::<Result<Vec<_>>>() {
                    Ok(events) => events,
                    Err(e) => { self.notice = e.to_string(); return; }
                };
                let mode = if rec[60] <= 2 { rec[60] } else { 0 };
                macro_events.insert(SLOTS_HERE[i], (events, mode, rec[61].max(1)));
            }
        }
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.busy = true;
        self.notice = "Writing and reading back…".into();
        std::thread::spawn(move || {
            let r = apply_direct(raw, &new, &macro_events).map_err(|e| e.to_string());
            let _ = tx.send((Pending::Apply, r));
        });
        let _ = old;
    }

    fn apply_done(&mut self, result: Result<Blocks, String>) {
        self.busy = false;
        match result {
            Ok(raw) => {
                // Pointer speed and scrolling follow the desktop where the OS exposes it.
                let old = self.store.profiles[self.store.active].clone();
                let mut host_err: Option<String> = None;
                if old["DPI_SPEED"] != self.p["DPI_SPEED"] {
                    if let Err(e) = platform::set_pointer_speed(self.p["DPI_SPEED"]) {
                        host_err = Some(e.to_string());
                    }
                }
                if old["WHEEL_SPEED"] != self.p["WHEEL_SPEED"] {
                    if let Err(e) = platform::set_scroll_speed(self.p["WHEEL_SPEED"]) {
                        host_err = Some(e.to_string());
                    }
                }
                let mut values = self.p.clone();
                if decode(&raw, &mut values).is_ok() {
                    self.p = values;
                }
                self.store.active = self.index;
                self.store.profiles[self.index] = self.p.clone();
                match self.persist() {
                    Ok(()) => {}
                    Err(e) => {
                        self.notice = format!("Profile save failed: {e}");
                        return;
                    }
                }
                self.raw = Some(raw);
                self.notice = host_err.map(|e| format!("Device verified. {e}")).unwrap_or_else(|| "Verified by USB readback · Click USB to reload".into());
            }
            Err(e) => {
                if e.contains("Connect one VX9S") { self.raw = None; }
                self.notice = format!("{e} · Click USB to reload device settings");
            }
        }
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::new(x, y), egui::Vec2::new(w, h))
    }

    fn slider(&self, ui: &mut egui::Ui, x: f32, y: f32, w: f32, value: i32, lo: i32, hi: i32, inverted: bool) -> Option<i32> {
        let rect = self.rect(x - 10.0, y - 15.0, w + 20.0, 30.0);
        let resp = ui.interact(rect, egui::Id::new(format!("slider{x}{y}")), egui::Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
        // Use the same integer grid for hit testing, ticks and thumb placement.
        let steps = (hi - lo).max(1);
        let point = |i: i32| egui::pos2(x + w * i as f32 / steps as f32, y);
        let nearest = ui.input(|i| i.pointer.interact_pos()).map(|pos| {
            (((pos.x - x) / w).clamp(0., 1.) * steps as f32).round() as i32
        });
        let picked = nearest.filter(|_| resp.clicked() || resp.dragged());
        let current = picked.unwrap_or_else(|| if inverted { hi - value } else { value - lo }).clamp(0, steps);
        let painter = ui.painter();
        painter.line_segment([point(0), point(steps)], egui::Stroke::new(2., egui::Color32::from_rgb(193, 206, 233)));
        painter.line_segment([point(0), point(current)], egui::Stroke::new(2., horizon::SKY));
        for i in 0..=steps {
            let color = if i <= current { horizon::SKY } else { egui::Color32::from_rgb(120, 142, 186) };
            if resp.hovered() && nearest == Some(i) && i != current {
                painter.circle_filled(point(i), 5., horizon::SKY);
            } else if steps > 24 {
                let dy = egui::vec2(0., if i % 4 == 0 { 5. } else { 3. });
                painter.line_segment([point(i) - dy, point(i) + dy], egui::Stroke::new(1.5, color));
            } else {
                painter.circle_filled(point(i), 3., color);
            }
        }
        painter.circle_filled(point(current), 8., horizon::SKY);
        painter.circle_filled(point(current), 3.5, egui::Color32::WHITE);
        picked.map(|i| if inverted { hi - i } else { lo + i })
    }

    fn set_key(&mut self, key: &str, v: i32) {
        self.p.insert(key.to_string(), v);
    }

    fn open_event(&mut self, edit: bool) {
        self.recording = false;
        self.event_action = 0;
        self.motion = (0,0);
        self.dpi_code = 1;
        self.led_params = LedProgram::parse(LED_PRESETS[0]).unwrap();
        self.event_position = if self.event_row.is_some() { 1 } else { 0 };
        self.insert_key.clear();
        self.insert_delay = "50".into();
        if edit {
            let Some(row) = self.event_row else { return };
            let e = rec_events(&self.macros[self.macro_sel].record)[row];
            self.event_position = 3;
            self.event_action = if e[1] == 0 { DELAY_EDITOR } else { e[0] };
            if e[1] == 246 { self.motion = events::coordinates(&e); }
            if e[1] == 248 { self.dpi_code = e[2].clamp(1,15); }
            if e[1] == 249 {
                if let Ok(event) = Event::read(&self.macros[self.macro_sel].record, e) {
                    self.led_params = LedProgram::parse(&event.led).expect("validated LED event");
                }
            }
            self.insert_key = if e[1].is_ascii_digit() || e[1].is_ascii_uppercase() {
                (e[1] as char).to_string()
            } else { format!("{:02}", e[1]) };
            self.insert_delay = u16::from_le_bytes([e[6], e[7]]).to_string();
        }
        self.insert_for = Some(self.macro_sel);
    }

    fn library(&self) -> Library {
        Library { store: self.store.clone(), macros: self.macros.clone() }
    }

    fn save_macros(&mut self) {
        if let Err(e) = self.persist() { self.notice = format!("Macro save failed: {e}"); }
    }

    fn change_library(&mut self, change: impl FnOnce(&mut Library, &mut Profile) -> Result<usize>) -> Result<()> {
        if self.busy { bail!("Wait for USB operation to finish"); }
        let mut next = self.library();
        let mut draft = self.p.clone();
        let selected = change(&mut next, &mut draft)?;
        next.save(&data_dir())?;
        self.store = next.store;
        self.macros = next.macros;
        self.p = draft;
        self.macro_sel = selected;
        self.recording = false;
        self.event_row = None;
        self.insert_for = None;
        self.notice.clear();
        Ok(())
    }

    fn new_macro(&mut self) {
        let sel = self.macro_sel;
        if let Err(e) = self.change_library(|lib, p| lib.edit(p, sel, Edit::Add, "")) {
            self.notice = e.to_string();
        }
    }

    fn import_group(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("Macro group", &["dat"]).pick_file() {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            if let Err(e) = self.change_library(|lib, _| lib.append_group(&stem, read_dat(&path)?)) {
                self.notice = e.to_string();
            }
        }
    }

    fn export_group(&mut self, readable: bool) {
        if let Some(rec) = self.macros.get(self.macro_sel) {
            let group = rec.group.clone();
            let (label, ext) = if readable { ("Readable macro list", "txt") } else { ("Macro group", "dat") };
            if let Some(path) = rfd::FileDialog::new().add_filter(label, &[ext]).set_file_name(format!("{group}.{ext}")).save_file() {
                let content = if readable {
                    readable_group(&group, &self.macros)
                } else {
                    let recs: Vec<_> = self.macros.iter().filter(|m| m.group == group).collect();
                    let mut lines = vec!["[Init]".to_string(), "DAT_VER=3".to_string(), "[Macros]".to_string(), format!("macroNum={}", recs.len())];
                    for (i, r) in recs.iter().enumerate() {
                        lines.push(format!("{i}={}", r.record.iter().map(|b| format!("{b:03}")).collect::<String>()));
                    }
                    lines.join("\r\n") + "\r\n"
                };
                self.notice = match std::fs::write(&path, content) {
                    Ok(()) => format!("Exported {}", path.file_name().unwrap_or_default().to_string_lossy()),
                    Err(e) => format!("Export failed: {e}"),
                };
            }
        }
    }

    fn update_impl(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Poll background worker.
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok((Pending::Reload, r)) => self.reload_done(r),
                Ok((Pending::Apply, r)) => self.apply_done(r),
                Err(_) => {}
            }
        }
        if self.busy {
            ctx.request_repaint();
        }
        // Recording: capture key events.
        if self.recording {
            let mut stop = false;
            let mut new_events: Vec<[u8; 8]> = Vec::new();
            ctx.input(|i| {
                for ev in &i.events {
                    if let egui::Event::Key { key, pressed, .. } = ev {
                        if *key == egui::Key::Escape && *pressed {
                            stop = true;
                        } else if let Some(vk) = vk_from_key(*key) {
                            new_events.push([if *pressed { 1 } else { 2 }, vk as u8, 0, 0, 0, 0, 20, 0]);
                        }
                    }
                }
            });
            if !new_events.is_empty() {
                if let Some(rec) = self.macros.get_mut(self.macro_sel) {
                    let mut evs = rec_events(&rec.record);
                    evs.extend(new_events);
                    if evs.len() > 255 { evs.truncate(255); }
                    rec_set_events(&mut rec.record, &evs);
                }
                let result = if self.recording_saved {
                    self.library().continue_recording(&data_dir())
                } else {
                    self.persist()
                };
                match result {
                    Ok(()) => self.recording_saved = true,
                    Err(e) => self.notice = format!("Macro save failed: {e}"),
                }
            }
            if stop { self.recording = false; }
        }
        self.dashboard(ctx);
    }

    fn load_backup(&mut self, path: PathBuf) -> Result<()> {
        let bytes = std::fs::read(path)?;
        // Legacy single-profile exports are drafts, not library replacements.
        if let Ok(fields) = serde_json::from_slice::<Profile>(&bytes) {
            if fields.is_empty() { bail!("Empty profile"); }
            let mut draft = defaults();
            draft.extend(fields);
            validate(&draft)?;
            self.stage = draft["DPI_LEVEL"] as usize;
            self.p = draft;
            self.notice = "Profile loaded · Apply to save it to the mouse".into();
        } else {
            self.backups = Some(Backups::Confirm(Library::read_backup(&bytes)?));
        }
        Ok(())
    }

    fn backup_dialog(&mut self, ctx: &egui::Context, dialog: Backups) -> Result<()> {
        let icons = self.art.icons.clone();
        let mut keep = true;
        let modal = egui::Modal::new(egui::Id::new("backups")).frame(horizon::dialog_frame(ctx)).show(ctx, |ui| -> Result<()> {
            ui.set_width(410.);
            ui.spacing_mut().item_spacing.y = 10.;
            match &dialog {
                Backups::Menu => {
                    horizon::dialog_heading(ui,"Backups");
                    ui.label("Kanata keeps your previous save automatically.");
                    ui.label("A backup includes all four profiles, button assignments and macros.");
                    ui.add_space(6.);
                    if horizon::icon_option(ui,&icons,Icon::Copy,"Save a copy…",false,true) {
                        if let Some(path) = rfd::FileDialog::new().add_filter("Kanata backup", &["json"])
                            .set_file_name("kanata-backup.json").save_file() {
                            let mut copy = self.library();
                            copy.store.active = self.index;
                            copy.store.profiles[self.index] = self.p.clone();
                            copy.write_backup(&path)?;
                            self.notice = "Backup saved · All four profiles and macros included".into();
                            keep = false;
                        }
                    }
                    let previous = data_dir().join("previous.json");
                    if horizon::icon_option(ui,&icons,Icon::Undo,"Restore previous save",false,previous.is_file()) {
                        self.load_backup(previous)?;
                        keep = false;
                    }
                    if horizon::icon_option(ui,&icons,Icon::Folder,"Open backup or profile…",false,true) {
                        if let Some(path) = rfd::FileDialog::new().add_filter("Kanata JSON", &["json"]).pick_file() {
                            self.load_backup(path)?;
                            keep = false;
                        }
                    }
                    if horizon::dialog_actions(ui,"",true,false).1 { keep=false; }
                }
                Backups::Confirm(copy) => {
                    horizon::dialog_heading(ui,"Restore backup?");
                    let macros=if copy.macros.len()==1 {"1 macro".to_owned()} else {format!("{} macros",copy.macros.len())};
                    ui.label(format!("Replace your four local profiles and {macros} with this backup? Unsaved edits will be discarded."));
                    ui.label("The mouse changes only when you click Apply.");
                    let (restore,cancel)=horizon::dialog_actions(ui,"Restore",true,false);
                    if cancel { keep=false; }
                    if restore {
                        copy.save(&data_dir())?;
                        self.store = copy.store.clone();
                        self.macros = copy.macros.clone();
                        self.index = self.store.active;
                        self.p = self.store.profiles[self.index].clone();
                        self.stage = self.p["DPI_LEVEL"] as usize;
                        self.macro_sel = 0;
                        self.event_row = None;
                        self.notice = "Backup restored · Apply to write the selected profile to the mouse".into();
                        keep = false;
                    }
                }
            }
            Ok(())
        });
        let dismissed = modal.should_close();
        modal.inner?;
        if keep && !dismissed {
            self.backups = Some(dialog);
        }
        Ok(())
    }

    fn draw_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(dialog) = self.backups.take() {
            if let Err(e) = self.backup_dialog(ctx, dialog) {
                self.notice = format!("Backup error: {e}");
            }
            return;
        }
        if let Some((op, sel, mut name)) = self.group_dialog.take() {
            let mut cancel = false;
            let mut confirm = false;
            let modal=egui::Modal::new(egui::Id::new("group_dialog")).frame(horizon::dialog_frame(ctx)).show(ctx, |ui| {
                ui.set_width(410.);
                ui.spacing_mut().item_spacing.y=10.;
                horizon::dialog_heading(ui,match op {
                    Edit::Create => "New group", Edit::Rename => "Rename group",
                    Edit::RenameMacro => "Rename macro",
                    Edit::Delete => "Delete group", _ => "Reset all groups",
                });
                if matches!(op, Edit::Create | Edit::Rename | Edit::RenameMacro) {
                    ui.add(egui::TextEdit::singleline(&mut name).desired_width(ui.available_width()));
                } else {
                    if op == Edit::Delete { ui.label(format!("Group: {name}")); }
                    ui.label("Unassigned macros will be deleted. Assigned macros move to Recovered.");
                }
                let safe=matches!(op,Edit::Create|Edit::Rename|Edit::RenameMacro);
                let label=match op {Edit::Create=>"Create",Edit::Rename|Edit::RenameMacro=>"Save",Edit::Delete=>"Delete",_=>"Reset"};
                (confirm,cancel)=horizon::dialog_actions(ui,label,!safe || !name.trim().is_empty(),safe);
            });
            cancel|=modal.should_close();
            if confirm {
                if let Err(e) = self.change_library(|lib, p| lib.edit(p, sel, op, &name)) {
                    self.notice = e.to_string();
                }
            } else if !cancel {
                self.group_dialog = Some((op, sel, name));
            }
        }
        if let Some((prefix, idx)) = self.color_for.clone() {
            let mut close = false;
            let mut apply = false;
            let modal=egui::Modal::new(egui::Id::new("colour")).frame(horizon::dialog_frame(ctx)).show(ctx, |ui| {
                horizon::dialog_heading(ui,"Color");
                egui::color_picker::color_picker_color32(ui, &mut self.color_val, egui::color_picker::Alpha::Opaque);
                (apply,close)=horizon::dialog_actions(ui,"Use color",true,true);
            });
            close|=modal.should_close();
            if apply {
                let c = self.color_val;
                self.p.insert(format!("{prefix}{idx}_R"), device_channel(c.r()));
                self.p.insert(format!("{prefix}{idx}_G"), device_channel(c.g()));
                self.p.insert(format!("{prefix}{idx}_B"), device_channel(c.b()));
                self.color_for = None;
            }
            if close { self.color_for = None; }
        }
        if let Some(i) = self.shortcut_for {
            let mut close = false;
            let mut apply = false;
            let modal=egui::Modal::new(egui::Id::new("shortcut")).frame(horizon::dialog_frame(ctx)).show(ctx, |ui| {
                ui.set_width(430.);
                ui.spacing_mut().item_spacing.y=10.;
                horizon::dialog_heading(ui,"Shortcut");
                ui.horizontal(|ui| {
                for (b, name) in ["Ctrl", "Shift", "Alt", "Win"].iter().enumerate() {
                    ui.checkbox(&mut self.shortcut_mods[b], *name);
                }
                });
                let key_width=ui.available_width();
                ui.horizontal(|ui| {
                    ui.label("Key:");
                    ui.add(egui::TextEdit::singleline(&mut self.shortcut_key).desired_width((key_width-43.).max(120.)));
                });
                ui.label("A–Z, 0–9, F1–F12, Enter, Esc, Backspace, Tab, Space");
                ui.label("Up, Down, Left, Right · Up to two modifiers");
                let valid = shortcut_vk(&self.shortcut_key).is_some()
                    && self.shortcut_mods.iter().filter(|m| **m).count() <= 2;
                (apply,close)=horizon::dialog_actions(ui,"Assign",valid,true);
            });
            close|=modal.should_close();
            if apply {
                if let Some(vk) = shortcut_vk(&self.shortcut_key) {
                    let mask: i32 = self.shortcut_mods.iter().enumerate().filter(|(_, v)| **v).map(|(b, _)| 1 << b).sum();
                    self.p.insert(format!("K{i}"), 4096 | (mask << 8) | vk);
                }
                self.shortcut_for = None;
            }
            if close {
                self.shortcut_for = None;
            }
        }
        if let Some(sel) = self.insert_for {
            let icons = self.art.icons.clone();
            let mut close = false;
            let mut apply = false;
            let editing = self.event_position == 3;
            let title = if editing { "Change Parameters" } else { "Insert Event" };
            let modal=egui::Modal::new(egui::Id::new("event_editor")).frame(horizon::dialog_frame(ctx)).show(ctx, |ui| {
                ui.set_width(470.);
                ui.spacing_mut().item_spacing.y = 10.;
                horizon::dialog_heading(ui,title);
                if !editing && self.event_row.is_some() {
                    horizon::dialog_row(ui, "Position", |ui| {
                        horizon::dialog_segments(ui, &mut self.event_position, &[(2,"Before"),(1,"After"),(0,"At end")]);
                    });
                }
                let tabs = [(Icon::Key, "Key & mouse", 0u8, 2u8), (Icon::Move, "Move", 3, 6),
                    (Icon::Dpi, "DPI", 9, 10), (Icon::Led, "Lighting", 13, 15),
                    (Icon::Delay, "Wait", DELAY_EDITOR, DELAY_EDITOR)];
                let tab_w = (ui.available_width() - 16.) / 5.;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    for (icon,label,first,last) in tabs {
                        let selected = (first..=last).contains(&self.event_action);
                        if horizon::icon_tab(ui, &icons, icon, label, selected, egui::vec2(tab_w, 54.)) {
                            self.event_action = if editing && first == 0 { 1 } else { first };
                        }
                    }
                });
                ui.add_space(2.);
                match self.event_action {
                    DELAY_EDITOR => {}
                    3..=6 => {
                        horizon::dialog_row(ui, "Move", |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(18., 18.), egui::Sense::hover());
                                icons.paint(ui, r, Icon::Move, horizon::MUTED);
                                horizon::dialog_caption(ui, "X");
                                ui.add(egui::DragValue::new(&mut self.motion.0).range(-32767..=32767));
                                ui.add_space(12.);
                                horizon::dialog_caption(ui, "Y");
                                ui.add(egui::DragValue::new(&mut self.motion.1).range(-32767..=32767));
                            });
                        });
                        horizon::dialog_note(ui, "Relative movement in pixels.");
                    }
                    9 | 10 => {
                        horizon::dialog_row(ui, "Action", |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 6.;
                                if horizon::icon_option(ui, &icons, Icon::Dpi, "Set DPI", self.event_action == 9, true) {
                                    self.event_action = 9;
                                }
                                if horizon::icon_option(ui, &icons, Icon::Undo, "Restore previous DPI", self.event_action == 10, true) {
                                    self.event_action = 10;
                                }
                            });
                        });
                        if self.event_action == 9 {
                            horizon::dialog_row(ui, "DPI stage", |ui| {
                                egui::ComboBox::from_id_salt("dpi_stage")
                                    .selected_text(format!("{} DPI", DPI_VALUES[(self.dpi_code - 1) as usize]))
                                    .show_ui(ui, |ui| {
                                        for (i, v) in DPI_VALUES.iter().enumerate() {
                                            ui.selectable_value(&mut self.dpi_code, i as u8 + 1, format!("{v} DPI"));
                                        }
                                    });
                            });
                        }
                    }
                    13..=15 => {
                        horizon::dialog_row(ui, "Mode", |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.;
                                let w = (ui.available_width() - 12.) / 3.;
                                for n in 0..3u8 {
                                    if horizon::icon_chip(ui, &icons, Icon::Led, &format!("Mode {}", n + 1),
                                        self.event_action == 13 + n, Some(w)) {
                                        self.event_action = 13 + n;
                                    }
                                }
                            });
                        });
                        horizon::dialog_note(ui, "Mode 1 played in device tests. Modes 2 and 3 had no visible effect.");
                        horizon::dialog_row(ui, "Presets", |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.;
                                for (i, preset) in LED_PRESETS.iter().enumerate() {
                                    if horizon::text_chip(ui, &format!("Preset {}", i + 1), false, None) {
                                        self.led_params = LedProgram::parse(preset).unwrap();
                                    }
                                }
                            });
                        });
                        let user_colors: [egui::Color32; 8] = std::array::from_fn(|i| {
                            if i == 0 { horizon::MUTED } else {
                                let c = |k: &str| (self.p[&format!("LED_USER{}{k}", i - 1)] * 17).clamp(0, 255) as u8;
                                egui::Color32::from_rgb(c("_R"), c("_G"), c("_B"))
                            }
                        });
                        let steps = &mut self.led_params.steps;
                        let len = steps.len();
                        let mut remove = None;
                        horizon::dialog_row(ui, "Steps", |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 6.;
                                egui::ScrollArea::vertical().max_height(200.).show(ui, |ui| {
                                    for (i, step) in steps.iter_mut().enumerate() {
                                        ui.horizontal(|ui| {
                                            ui.add_sized([20., 26.], egui::Label::new(egui::RichText::new((i + 1).to_string()).color(horizon::MUTED)));
                                            ui.add_sized([58., 26.], egui::DragValue::new(&mut step.effect).range(0..=11).clamp_existing_to_range(false))
                                                .on_hover_text("Effect");
                                            let (sw, _) = ui.allocate_exact_size(egui::vec2(12., 12.), egui::Sense::hover());
                                            let swatch = if step.defined_color() || !(1..=7).contains(&step.color) {
                                                horizon::MUTED
                                            } else {
                                                user_colors[usize::from(step.color)]
                                            };
                                            ui.painter().circle_filled(sw.center(), 5., swatch);
                                            if step.defined_color() {
                                                ui.add_sized([52., 26.], egui::Label::new(egui::RichText::new("Defined").color(horizon::MUTED)));
                                            } else {
                                                let mut color = step.color;
                                                if ui.add_sized([52., 26.], egui::DragValue::new(&mut color).range(0..=255)).changed() {
                                                    step.color = color;
                                                }
                                            }
                                            let mut ms = step.duration_ms();
                                            if ui.add_sized([104., 26.], egui::DragValue::new(&mut ms).range(0..=31110).speed(122.).suffix(" ms"))
                                                .on_hover_text("Time adjusts in 122 ms steps").changed() {
                                                step.ticks = ((ms + 61) / 122) as u8;
                                            }
                                            if horizon::icon_square(ui, &icons, Icon::Remove, len > 1, 24.) {
                                                remove = Some(i);
                                            }
                                        });
                                    }
                                });
                                if let Some(i) = remove { steps.remove(i); }
                                ui.horizontal(|ui| {
                                    if horizon::icon_button(ui, &icons, Icon::Plus, "Add step") && steps.len() < 16 {
                                        steps.push(*steps.last().unwrap());
                                    }
                                    horizon::dialog_caption(ui, &format!("{} of 16 steps · time in 122 ms increments", steps.len()));
                                });
                            });
                        });
                    }
                    _ => {
                        horizon::dialog_row(ui, "Action", |ui| {
                            let all = [(Icon::Tap, "Tap", 0u8), (Icon::Down, "Down", 1), (Icon::Up, "Up", 2)];
                            let choices = if editing { &all[1..] } else { &all[..] };
                            let w = (ui.available_width() - 6. * (choices.len() as f32 - 1.)) / choices.len() as f32;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.;
                                for &(icon, label, val) in choices {
                                    if horizon::icon_chip(ui, &icons, icon, label, self.event_action == val, Some(w)) {
                                        self.event_action = val;
                                    }
                                }
                            });
                        });
                        horizon::dialog_row(ui, "Key", |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(18., 18.), egui::Sense::hover());
                                icons.paint(ui, r, Icon::Key, horizon::MUTED);
                                ui.add(egui::TextEdit::singleline(&mut self.insert_key)
                                    .margin(egui::Margin::symmetric(10, 6))
                                    .hint_text("A, Space, F1 or 65").desired_width(ui.available_width()));
                            });
                        });
                        horizon::dialog_row(ui, "Mouse", |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.;
                                let w = (ui.available_width() - 12.) / 3.;
                                for (icon, label, code) in [(Icon::LeftClick, "Left", "240"),
                                    (Icon::RightClick, "Right", "241"), (Icon::MiddleClick, "Middle", "242")] {
                                    if horizon::icon_chip(ui, &icons, icon, label, self.insert_key == code, Some(w)) {
                                        self.insert_key = code.into();
                                    }
                                }
                            });
                        });
                    }
                }
                horizon::dialog_row(ui, if self.event_action == DELAY_EDITOR { "Wait" } else { "Delay" }, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.insert_delay).margin(egui::Margin::symmetric(10, 6)).desired_width(96.));
                        horizon::dialog_caption(ui, if self.event_action == DELAY_EDITOR { "ms (1–10000)" } else { "ms" });
                    });
                });
                if self.event_action == DELAY_EDITOR {
                    horizon::dialog_note(ui, "Wait without sending a key or mouse action.");
                }
                let valid = (self.event_action > 2 || event_key(&self.insert_key).is_some())
                        && self.insert_delay.trim().parse::<u16>().is_ok_and(|ms|
                            self.event_action != DELAY_EDITOR || (1..=10000).contains(&ms));
                (apply,close)=horizon::dialog_actions(ui,if editing {"Save"} else {"Insert"},valid,true);
            });
            close|=modal.should_close();
            if apply {
                let key = if self.event_action > 2 { Some(0) } else { event_key(&self.insert_key) };
                if let (Some(code), Ok(delay)) = (key, self.insert_delay.trim().parse::<u16>()) {
                    if self.event_action <= 2 && !matches!(code, 240..=242) && vx9s_standalone::vk_to_hid(code.into()).is_none() {
                        self.notice = "Unsupported key code".into();
                        return;
                    }
                    if let Some(rec) = self.macros.get_mut(sel) {
                        let mut evs = rec_events(&rec.record);
                        let pos = match (self.event_position, self.event_row) {
                            (1, Some(i)) => i + 1,
                            (2 | 3, Some(i)) => i,
                            _ => evs.len(),
                        };
                        if pos > evs.len() || (editing && pos == evs.len()) { return; }
                        if !editing && evs.len() >= 255 { self.notice = "Limit: 255 events".into(); return; }
                        let mut e = match self.event_action {
                            DELAY_EDITOR => events::delay(delay),
                            3..=6 => events::xy(self.motion.0, self.motion.1),
                            9 => [9,248,self.dpi_code,0,0,0,0,0],
                            10 => [10,248,0,0,0,0,0,0],
                            13..=15 => {
                                let Some(slot) = (0u8..5).find(|&s| !evs.iter().enumerate().any(|(j, old)|
                                    (!editing || j != pos) && old[1] == 249 && old[2] == s)) else {
                                    self.notice = "Maximum five LED tables".into(); return;
                                };
                                let bytes = self.led_params.bytes().expect("editor limits LED step count");
                                let start = LED_BASE + 68 * slot as usize;
                                rec.record[start..start+68].fill(0);
                                rec.record[start..start+bytes.len()].copy_from_slice(&bytes);
                                [self.event_action,249,slot,0,0,0,0,0]
                            }
                            _ => [self.event_action.max(1),code,0,0,0,0,0,0],
                        };
                        e[6..8].copy_from_slice(&delay.to_le_bytes());
                        if editing { evs[pos] = e; } else {
                            evs.insert(pos, e);
                            if self.event_action == 0 {
                                e[0] = 2;
                                evs.insert(pos + 1, e);
                            }
                        }
                        if evs.len() > 255 {
                            self.notice = "Limit: 255 events".into();
                            return;
                        }
                        self.event_row = Some(pos + usize::from(self.event_action == 0));
                        rec_set_events(&mut rec.record, &evs);
                    }
                    self.save_macros();
                } else {
                    self.notice = "Enter a key code and a delay of 0–65535 ms".into();
                    return;
                }
                self.insert_for = None;
            }
            if close {
                self.insert_for = None;
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.update_impl(ctx, frame)
    }
}

fn event_key(text: &str) -> Option<u8> {
    let key = text.trim();
    if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() {
        return Some(key.as_bytes()[0]);
    }
    key.parse().ok().or_else(|| shortcut_vk(key).map(|v| v as u8))
}

fn shortcut_vk(text: &str) -> Option<i32> {
    (0..=255).find(|&vk| vx9s_standalone::vk_to_hid(vk).is_some()
        && shortcut_name(vk as u8).eq_ignore_ascii_case(text.trim()))
}

fn main() -> eframe::Result {
    platform::init_process();
    let icon = {
        let img = image::load_from_memory(include_bytes!("../assets/vx9s.png"))
            .expect("vx9s.png").to_rgba8();
        let (w, h) = img.dimensions();
        egui::IconData { rgba: img.into_raw(), width: w, height: h }
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1024.0, 737.0])
        .with_resizable(false)
        .with_decorations(false)
        .with_icon(icon);
    if let Some(app_id) = platform::window_app_id() {
        viewport = viewport.with_app_id(app_id);
    }
    let options = eframe::NativeOptions {
        vsync: true,
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Kanata",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
