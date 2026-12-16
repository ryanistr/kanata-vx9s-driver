// VX9S Standalone — native Windows GUI (eframe/egui) over the lib codec.
#![cfg(windows)]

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
const TABS: [&str; 4] = ["Base Setting", "Macro", "Advanced Setting", "LED Setting"];
const TAB_FILES: [&str; 4] = ["main", "mac", "advanced", "led"];
const EXTENDED: &[(i32, &str)] = &[
    (12, "Show Desktop"), (13, "Double Click"), (14, "Rapid Fire"), (15, "LED Loop"),
    (16, "DPI +"), (17, "DPI -"), (18, "Fn"), (19, "Office"), (20, "Game I"), (21, "Game II"), (22, "Game III"),
    (23, "Browser"), (24, "Media Player"), (25, "Mail"), (26, "Volume Up"), (27, "Volume Down"),
    (28, "Previous Track"), (29, "Next Track"), (30, "Mute"), (31, "Play/Pause"), (32, "Calculator"),
    (33, "Copy"), (34, "Paste"), (35, "My Computer"), (36, "Undo"), (37, "Lock PC"),
    (38, "Close Window"), (39, "Select All"), (40, "Search"),
];
const SPEEDS: [u32; 11] = [1, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20];
const KEYS: [(f32, f32); 6] = [
    (350.0, 253.0), (350.0, 328.0), (350.0, 401.0),
    (822.0, 253.0), (822.0, 328.0), (822.0, 401.0),
];
const PROFILES_X: [f32; 4] = [57.0, 148.0, 240.0, 332.0];
const SLOTS_HERE: [usize; 6] = [0, 2, 1, 5, 4, 3];
const TAB_X: [f32; 4] = [100.0, 270.0, 750.0, 920.0];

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
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("VX9S-Standalone")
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

// ---------- Windows settings ----------
fn spi_get(code: u32) -> u32 {
    let mut value: u32 = 0;
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
            code, 0, &mut value as *mut u32 as *mut core::ffi::c_void, 0);
    }
    value
}
fn windows_settings() -> (i32, i32) {
    let speed = spi_get(112);
    let dpi = (1..=11).min_by_key(|i| (SPEEDS[(i - 1) as usize] as i32 - speed as i32).abs()).unwrap_or(6);
    let wheel = spi_get(104).clamp(1, 11) as i32;
    (dpi, wheel)
}
fn spi_set(code: u32, param: usize, value: usize) -> Result<()> {
    let ok = unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
            code, param as u32, value as *mut core::ffi::c_void, 3)
    };
    if ok == 0 { bail!("Windows settings update failed"); }
    Ok(())
}

// ---------- Macro DAT files ----------
use vx9s_standalone::library::{Edit, Library, MacroRec, macro_name, shortcut_name, readable_group};
use vx9s_standalone::events::{self, Event, DPI_VALUES, LED_BASE, LED_PRESETS, LedProgram};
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
struct App {
    store: Store,
    p: Profile,
    index: usize,
    tab: usize,
    stage: usize,
    raw: Option<Blocks>,
    notice: String,
    busy: bool,
    rx: Option<Receiver<(Pending, Result<Blocks, String>)>>,
    textures: BTreeMap<String, egui::TextureHandle>,
    open_menu: Option<String>,
    macros: Vec<MacroRec>,
    macro_sel: usize,
    group_dialog: Option<(Edit, usize, String)>,
    recording: bool,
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
        ctx.set_visuals(egui::Visuals::dark());
        let mut textures = BTreeMap::new();
        for (tab, name) in TAB_FILES.iter().enumerate() {
            for state in ["normal", "down"] {
                let bytes: &[u8] = match (tab, state) {
                    (0, "normal") => include_bytes!("../assets/main_normal.jpg"),
                    (0, _) => include_bytes!("../assets/main_down.jpg"),
                    (1, "normal") => include_bytes!("../assets/mac_normal.jpg"),
                    (1, _) => include_bytes!("../assets/mac_down.jpg"),
                    (2, "normal") => include_bytes!("../assets/advanced_normal.jpg"),
                    (2, _) => include_bytes!("../assets/advanced_down.jpg"),
                    (_, "normal") => include_bytes!("../assets/led_normal.jpg"),
                    _ => include_bytes!("../assets/led_down.jpg"),
                };
                textures.insert(format!("{name}_{state}"), load_texture(ctx, &format!("{name}_{state}"), bytes));
            }
        }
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
            store, p, index: active,
            tab: std::env::var("VX9S_TAB").ok().and_then(|v| v.parse::<usize>().ok()).map(|v| v.min(3)).unwrap_or(0),
            stage: 0, raw: None,
            notice: String::new(), busy: false, rx: None,
            textures, open_menu: None, macros, macro_sel: 0, group_dialog: None,
            recording: false, shortcut_for: None, shortcut_key: String::new(),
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
                    let (dpi, wheel) = windows_settings();
                    values.insert("DPI_SPEED".into(), dpi);
                    values.insert("WHEEL_SPEED".into(), wheel);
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
            self.notice = "Connect one VX9S and click USB to reconnect.".into();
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
                // Windows DPI/wheel settings for changed host keys.
                let old = self.store.profiles[self.store.active].clone();
                let mut host_err: Option<String> = None;
                if old["DPI_SPEED"] != self.p["DPI_SPEED"] {
                    if let Err(e) = spi_set(113, 0, SPEEDS[(self.p["DPI_SPEED"] - 1) as usize] as usize) {
                        host_err = Some(e.to_string());
                    }
                }
                if old["WHEEL_SPEED"] != self.p["WHEEL_SPEED"] {
                    if let Err(e) = spi_set(105, self.p["WHEEL_SPEED"] as usize, 0) {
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
                self.notice = format!("{e} · Click USB to reload device settings");
            }
        }
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::new(x, y), egui::Vec2::new(w, h))
    }

    fn label(&self, ui: &mut egui::Ui, x: f32, y: f32, text: &str, color: egui::Color32) {
        let r = self.rect(x - 60.0, y - 10.0, 120.0, 20.0);
        ui.put(r, egui::Label::new(egui::RichText::new(text).color(color).size(15.0)).halign(egui::Align::Center));
    }

    fn slider(&self, ui: &mut egui::Ui, x: f32, y: f32, w: f32, value: i32, lo: i32, hi: i32, inverted: bool) -> Option<i32> {
        let rect = self.rect(x - 4.0, y - 12.0, w + 8.0, 24.0);
        let resp = ui.interact(rect, egui::Id::new(format!("slider{x}{y}")), egui::Sense::click_and_drag());
        let frac = ((value - lo) as f32 / (hi - lo).max(1) as f32).clamp(0.0, 1.0);
        let frac = if inverted { 1.0 - frac } else { frac };
        let kx = x + w * frac;
        let painter = ui.painter();
        painter.line_segment([egui::Pos2::new(x, y), egui::Pos2::new(x + w, y)], egui::Stroke::new(2.0, egui::Color32::from_gray(120)));
        painter.line_segment([egui::Pos2::new(x, y), egui::Pos2::new(kx, y)], egui::Stroke::new(2.0, egui::Color32::RED));
        painter.circle_stroke(egui::Pos2::new(kx, y), 7.0, egui::Stroke::new(2.0, egui::Color32::RED));
        if resp.clicked() || resp.dragged() {
            if let Some(pos) = ui.ctx().input(|i| i.pointer.interact_pos()) {
                let f = ((pos.x - x) / w).clamp(0.0, 1.0);
                let f = if inverted { 1.0 - f } else { f };
                let v = lo + (f * (hi - lo) as f32).round() as i32;
                return Some(v.clamp(lo, hi));
            }
        }
        None
    }

    fn dropdown(&mut self, ui: &mut egui::Ui, id: &str, x: f32, y: f32, w: f32, current: &str, items: &[String]) -> Option<usize> {
        let rect = self.rect(x, y, w, 34.0);
        let resp = ui.put(rect, egui::Button::new(egui::RichText::new(current).color(egui::Color32::WHITE))
            .fill(egui::Color32::from_black_alpha(175))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(120, 28, 28)))
            .min_size(rect.size()));
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let center = rect.right_center() - egui::vec2(11., 0.);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![center + egui::vec2(-4., -2.), center + egui::vec2(4., -2.), center + egui::vec2(0., 3.)],
            egui::Color32::LIGHT_GRAY, egui::Stroke::NONE));
        if resp.clicked() {
            self.open_menu = if self.open_menu.as_deref() == Some(id) { None } else { Some(id.to_string()) };
        }
        if self.open_menu.as_deref() == Some(id) {
            let mut chosen = None;
            egui::Area::new(egui::Id::new(format!("menu_{id}")))
                .fixed_pos(egui::Pos2::new(x, y + 36.0))
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style())
                        .fill(egui::Color32::from_black_alpha(238))
                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(120, 28, 28)))
                        .show(ui, |ui| {
                        for (j, item) in items.iter().enumerate() {
                            let b = egui::Button::new(egui::RichText::new(item).color(egui::Color32::WHITE))
                                .fill(egui::Color32::from_black_alpha(110))
                                .min_size(egui::vec2(190.0, 24.0));
                            if ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                chosen = Some(j);
                            }
                        }
                    });
                });
            if chosen.is_some() {
                self.open_menu = None;
            }
            return chosen;
        }
        None
    }

    fn set_key(&mut self, key: &str, v: i32) {
        self.p.insert(key.to_string(), v);
    }

    fn draw_base(&mut self, ui: &mut egui::Ui) {
        for i in 0..6 {
            let (x, y) = KEYS[i];
            let k = format!("K{i}");
            let v = self.p[&k];
            let label = if v == 9 {
                let idx = self.p[&format!("MACRO{i}")];
                if idx >= 0 && (idx as usize) < self.macros.len() {
                    macro_name(&self.macros[idx as usize].record)
                } else {
                    "Macro".to_string()
                }
            } else {
                key_label(v)
            };
            self.label(ui, x - 60.0, y, &label, egui::Color32::WHITE);
            let rect = self.rect(x - 163.0, y - 17.0, 178.0, 34.0);
            if ui.put(rect, invisible_btn()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.open_menu = Some(format!("key{i}"));
            }
            if self.open_menu.as_deref() == Some(format!("key{i}").as_str()) {
                let mut chosen: Option<i32> = None;
                let mut macro_pick: Option<usize> = None;
                let mut shortcut = false;
                egui::Area::new(egui::Id::new(format!("keymenu{i}")))
                    .fixed_pos(egui::Pos2::new(x - 158.0, y + 15.0))
                    .order(egui::Order::Foreground)
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            for n in 1..=6 {
                                if ui.button(NAMES[n as usize]).clicked() { chosen = Some(n); }
                            }
                            for (title, entries) in [("Extend", &EXTENDED[..6]), ("Media", &EXTENDED[10..]), ("Profiles Selection", &EXTENDED[6..10])] {
                                ui.menu_button(title, |ui| {
                                    for &(n, name) in entries {
                                        if ui.button(name).clicked() { chosen = Some(n); }
                                    }
                                });
                            }
                            if ui.button("Shortcut…").clicked() { shortcut = true; }
                            ui.separator();
                            egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                            ui.label("Macro:");
                            for (idx, m) in self.macros.iter().enumerate() {
                                if ui.button(format!("{} / {}", m.group, macro_name(&m.record))).clicked() {
                                    macro_pick = Some(idx);
                                }
                            }
                            });
                        });
                    });
                if let Some(n) = chosen {
                    self.set_key(&k, n);
                    self.open_menu = None;
                } else if let Some(idx) = macro_pick {
                    self.p.insert(k.clone(), 9);
                    self.p.insert(format!("MACRO{i}"), idx as i32);
                    self.open_menu = None;
                } else if shortcut {
                    self.open_menu = None;
                    self.shortcut_for = Some(i);
                    self.shortcut_key = if v >= 4096 { shortcut_name(v as u8) } else { String::new() };
                    self.shortcut_mods = std::array::from_fn(|b| v >= 4096 && v & (1 << (8 + b)) != 0);
                }
            }
        }
    }

    fn draw_advanced(&mut self, ui: &mut egui::Ui) {
        let rows: [(f32, f32, f32, &str, &str, i32, i32); 3] = [
            (139.0, 256.0, 291.0, "DPI_SPEED", "Mouse Sensitivity", 1, 11),
            (139.0, 488.0, 291.0, "WHEEL_SPEED", "Scroll Speed", 1, 11),
            (574.0, 256.0, 225.0, "FIRE_TIME", "Double Click Speed", 8, 300),
        ];
        for (x, y, w, key, label, lo, hi) in rows {
            self.label(ui, x + 53.0, y - 32.0, label, egui::Color32::WHITE);
            let cur = self.p[key];
            if let Some(v) = self.slider(ui, x + w * (lo as f32 / hi as f32), y, w * (1.0 - lo as f32 / hi as f32), cur, lo, hi, false) {
                self.set_key(key, v);
            }
            let suffix = if key == "FIRE_TIME" { format!("{cur} / {hi}ms") } else { format!("{cur} / {hi}") };
            self.label(ui, x + w + 46.0, y, &suffix, egui::Color32::WHITE);
        }
        self.label(ui, 610.0, 337.0, "DPI Control", egui::Color32::WHITE);
        for i in 0..6 {
            let x = 587.0 + (i as f32 * 56.4).round();
            let en_key = format!("DPI_SET_EN{i}");
            if self.p[&en_key] == 1 {
                ui.painter().rect_filled(self.rect(x - 5.0, 365.0, 10.0, 10.0), 0.0, egui::Color32::from_rgb(172, 0, 0));
            }
            if ui.put(self.rect(x - 12.0, 358.0, 24.0, 23.0), invisible_btn()).clicked() {
                let v = 1 - self.p[&en_key];
                self.set_key(&en_key, v);
            }
            let val = vx9s_standalone::DPI[self.p[&format!("DPI_SET{i}")] as usize];
            let col = if self.stage == i { egui::Color32::from_rgb(0, 191, 255) } else { egui::Color32::WHITE };
            self.label(ui, x, 408.0, &val.to_string(), col);
            let rgb = egui::Color32::from_rgb(
                display_channel(self.p[&format!("DPI{i}_R")]),
                display_channel(self.p[&format!("DPI{i}_G")]),
                display_channel(self.p[&format!("DPI{i}_B")]));
            ui.painter().rect_filled(self.rect(x - 13.0, 428.0, 26.0, 5.0), 0.0, rgb);
            if ui.put(self.rect(x - 25.0, 394.0, 51.0, 43.0), invisible_btn()).clicked() {
                self.stage = i;
                self.set_key("DPI_LEVEL", i as i32);
            }
            if ui.put(self.rect(x - 16.0, 424.0, 32.0, 14.0), invisible_btn()).clicked() {
                self.color_for = Some(("DPI".into(), i));
                self.color_val = rgb;
            }
        }
        let level = self.stage.min(5);
        let key = format!("DPI_SET{level}");
        if let Some(v) = self.slider(ui, 593.0, 466.0, 294.0, self.p[&key], 0, 16, false) {
            self.set_key(&key, v);
        }
    }

    fn draw_led(&mut self, ui: &mut egui::Ui) {
        let mode = self.p["LED_TYPE"];
        // Button Response (12) and LED Off (13) first for quick access.
        const LED_ORDER: [usize; 14] = [12, 13, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        let items: Vec<String> = LED_ORDER.iter().map(|&m| MODES[m].to_string()).collect();
        if let Some(j) = self.dropdown(ui, "ledmode", 655.0, 218.0, 174.0, MODES[mode as usize], &items) {
            self.set_key("LED_TYPE", LED_ORDER[j] as i32);
        }
        // The skin contains static swatches, slider rails and radio outlines.
        ui.painter().rect_filled(self.rect(586., 263., 307., 264.), 0., egui::Color32::BLACK);
        if [1, 3, 4, 5].contains(&mode) {
            for i in 0..7 {
                let x = 640.0 + i as f32 * 34.0;
                let rgb = egui::Color32::from_rgb(
                    display_channel(self.p[&format!("LED_USER{i}_R")]),
                    display_channel(self.p[&format!("LED_USER{i}_G")]),
                    display_channel(self.p[&format!("LED_USER{i}_B")]));
                ui.painter().rect_filled(self.rect(x, 282.0, 20.0, 20.0), 0.0, rgb);
                if ui.put(self.rect(x, 282.0, 20.0, 20.0), invisible_btn()).clicked() {
                    self.color_for = Some(("LED_USER".into(), i));
                    self.color_val = rgb;
                }
                let mut en = (self.p["CYC_7COL_EN"] >> i) & 1 == 1;
                if ui.put(self.rect(x, 314.0, 20.0, 22.0), egui::Checkbox::without_text(&mut en)).changed() {
                    let v = self.p["CYC_7COL_EN"] ^ (1 << i);
                    self.set_key("CYC_7COL_EN", v);
                }
            }
        }
        if [2, 3, 4, 5].contains(&mode) {
            self.label(ui, 637.0, 385.0, "Brightness", egui::Color32::WHITE);
            if let Some(v) = self.slider(ui, 692.0, 385.0, 169.0, self.p["LED_BRIGHT"], 0, 6, true) {
                self.set_key("LED_BRIGHT", v);
            }
        }
        if !matches!(mode, 2 | 9 | 12 | 13) {
            self.label(ui, 637.0, 414.0, "Speed", egui::Color32::WHITE);
            if let Some(v) = self.slider(ui, 692.0, 414.0, 169.0, self.p["LED_CYCTIME"], 0, 5, false) {
                self.set_key("LED_CYCTIME", v);
            }
        }
        if [3, 4, 5, 7].contains(&mode) {
            let mut sym = self.p["LED_FEATURE_SYMMETRY"] == 1;
            if ui.put(self.rect(610., 436., 120., 24.), egui::Checkbox::new(&mut sym, "Symmetry")).changed() {
                self.set_key("LED_FEATURE_SYMMETRY", i32::from(sym));
            }
        }
        let directions = match mode { 3 => 4, 4 | 5 => 3, 7 | 10 => 2, _ => 0 };
        if directions > 0 {
            let dirs = ["Clockwise", "Anti Clockwise", "Two way", "Overwrite"];
            let positions = [(616.0, 472.0), (756.0, 472.0), (616.0, 495.0), (756.0, 495.0)];
            for (d, (x, y)) in positions.iter().take(directions).enumerate() {
                let selected = self.p["LED_FEATURE_DIREC"] == d as i32;
                if ui.put(self.rect(x - 6., y - 11., 120., 22.), egui::RadioButton::new(selected, dirs[d])).clicked() {
                    self.set_key("LED_FEATURE_DIREC", d as i32);
                }
            }
        }
        if mode == 12 {
            let effects = [1, 3, 5, 4].map(|n| MODES[n].to_owned());
            let positions = [(200., 270.), (103., 222.), (301., 222.),
                             (333., 324.), (78., 345.), (73., 384.)];
            for (i, (x, y)) in positions.into_iter().enumerate() {
                let enable = format!("LED_REACT_EN{i}");
                let kind = format!("LED_REACT_TYPE{i}");
                let mut checked = self.p.get(&enable).copied().unwrap_or(1) != 0;
                let selected = self.p.get(&kind).copied().unwrap_or(0) as usize;
                let response = ui.put(self.rect(x - 3., y - 3., 20., 20.),
                    egui::Checkbox::without_text(&mut checked));
                if response.changed() {
                    self.p.insert(enable, i32::from(checked));
                }
                response.on_hover_text(format!("Button {}: {}", i + 1, key_label(self.p[&format!("K{i}")])));
                if let Some(j) = self.dropdown(ui, &kind, x + 18., y - 10., 162., &effects[selected], &effects) {
                    self.p.insert(kind, j as i32);
                }
            }
            return;
        }
        for (i, (x, y)) in [(265.0, 276.0), (365.0, 228.0), (165.0, 228.0), (395.0, 327.0), (137.0, 348.0), (137.0, 387.0)].iter().enumerate() {
            self.label(ui, *x, *y, &key_label(self.p[&format!("K{i}")]), egui::Color32::WHITE);
        }
    }

    fn draw_macros(&mut self, ui: &mut egui::Ui) {
        // Three list boxes like the original: macros | events | raw
        let items: Vec<String> = self.macros.iter().enumerate()
            .map(|(_, m)| format!("{} / {}", m.group, macro_name(&m.record))).collect();
        let mut chosen: Option<usize> = None;
        let mut edit = false;
        for (bi, bx) in [39.0f32, 280.0, 522.0].iter().enumerate() {
            egui::Area::new(egui::Id::new(format!("macbox{bi}")))
                .fixed_pos(egui::Pos2::new(*bx, 199.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::none().show(ui, |ui| {
                        ui.set_width(198.0);
                        ui.set_height(315.0);
                        egui::ScrollArea::vertical().max_height(315.0).show(ui, |ui| {
                            if bi == 0 {
                                for (idx, text) in items.iter().enumerate() {
                                    if ui.selectable_label(self.macro_sel == idx, text).clicked() {
                                        chosen = Some(idx);
                                    }
                                }
                            } else if let Some(rec) = self.macros.get(self.macro_sel) {
                                let events = rec_events(&rec.record);
                                if bi == 1 {
                                    for (ei, e) in events.iter().enumerate() {
                                        ui.horizontal(|ui| {
                                            let row = ui.selectable_label(self.event_row == Some(ei), describe_event(e));
                                            if self.insert_for.is_none() && (row.clicked() || row.double_clicked()) {
                                                self.event_row = Some(ei);
                                                edit = row.double_clicked();
                                            }
                                            if ui.small_button("Del").clicked() {
                                                chosen = Some(usize::MAX - ei);
                                            }
                                        });
                                    }
                                } else {
                                    ui.strong("LED parameters");
                                    for (index, e) in events.iter().enumerate().filter(|(_, e)| e[1] == 249) {
                                        ui.label(format!("Event {} · LED mode {}", index+1, e[0].saturating_sub(12)));
                                        match Event::read(&rec.record, *e).and_then(|ev| LedProgram::parse(&ev.led)) {
                                            Ok(program) => for step in program.steps {
                                                ui.label(step.description());
                                            },
                                            Err(_) => { ui.label("Invalid LED parameters"); }
                                        }
                                        ui.separator();
                                    }
                                }
                            }
                        });
                    });
                });
        }
        if let Some(c) = chosen {
            self.event_row = None;
            self.insert_for = None;
            self.recording = false;
            if c >= usize::MAX - 1000 {
                let ei = usize::MAX - c;
                if let Some(rec) = self.macros.get_mut(self.macro_sel) {
                    let mut evs = rec_events(&rec.record);
                    if ei < evs.len() { evs.remove(ei); }
                    rec_set_events(&mut rec.record, &evs);
                }
                self.save_macros();
            } else if c < self.macros.len() {
                self.macro_sel = c;
            }
        }
        // Buttons row
        for (x, label) in [(136.0, "Record"), (376.0, "Insert Event"), (620.0, "New Macro")] {
            if ui.put(self.rect(x - 95.0, 515.0, 190.0, 34.0), egui::Button::new(label)).clicked() {
                match label {
                    "Record" => { self.insert_for = None; self.recording = !self.recording; }
                    "Insert Event" => { self.open_event(false); }
                    _ => { self.insert_for = None; self.event_row = None; self.recording = false; self.new_macro(); }
                }
            }
        }
        // Playback mode (vendor-verified): record byte 60 = 0 specified,1 toggle,2 hold;
        // byte 61 = specified repeat count.
        if self.macro_sel < self.macros.len() {
            let mut mode = self.macros[self.macro_sel].record[60] as i32;
            let mut times = self.macros[self.macro_sel].record[61].max(1) as i32;
            let mut dirty = false;
            let modes = [(2, "Cycle until the key released"), (1, "Cycle until the key clicked again"), (0, "Specified cycle times")];
            for (i, (code, text)) in modes.into_iter().enumerate() {
                let y = [196.0, 236.0, 272.0][i];
                let width = if code == 0 { 158.0 } else { 250.0 };
                let hit = ui.interact(self.rect(742.0, y - 12.0, width, 24.0),
                    ui.id().with(("playback", code)), egui::Sense::click());
                if mode == code {
                    ui.painter().circle_filled(egui::pos2(762.0, y), 5.5, egui::Color32::RED);
                }
                ui.painter().text(egui::pos2(777.0, y), egui::Align2::LEFT_CENTER, text,
                    egui::FontId::proportional(13.0), if hit.hovered() { egui::Color32::WHITE } else { egui::Color32::LIGHT_GRAY });
                if hit.clicked() {
                    mode = code;
                    dirty = true;
                }
            }
            if mode == 0 && ui.put(self.rect(904.0, 263.0, 70.0, 18.0),
                egui::DragValue::new(&mut times).range(1..=255)).changed() {
                dirty = true;
            }
            if dirty {
                let rec = &mut self.macros[self.macro_sel].record;
                rec[60] = mode as u8;
                rec[61] = times as u8;
                self.save_macros();
            }
        }
        self.label(ui, 858.0, 303.0, "Macro editor", egui::Color32::WHITE);
        for (row, (op, title)) in [(Edit::Create, "New group"), (Edit::Rename, "Rename group"),
            (Edit::Delete, "Delete group"), (Edit::Reset, "Reset all groups"),
            (Edit::RenameMacro, "Rename macro")].into_iter().enumerate() {
            if ui.put(self.rect(750., 411. + row as f32 * 30., 220., 25.), egui::Button::new(title)).clicked() && !self.busy {
                self.recording = false;
                self.insert_for = None;
                let name = match op {
                    Edit::Create => String::new(),
                    Edit::RenameMacro => macro_name(&self.macros[self.macro_sel].record),
                    _ => self.macros[self.macro_sel].group.clone(),
                };
                self.group_dialog = Some((op, self.macro_sel, name));
            }
        }
        if ui.put(self.rect(750.0, 321.0, 220.0, 25.0), egui::Button::new("Import group")).clicked() {
            self.import_group();
        }
        if ui.put(self.rect(750.0, 351.0, 130.0, 25.0), egui::Button::new("Export readable TXT")).clicked() {
            self.export_group(true);
        }
        if ui.put(self.rect(885.0, 351.0, 85.0, 25.0), egui::Button::new("Export DAT")).clicked() {
            self.export_group(false);
        }
        if self.event_row.is_some() && (edit || ui.put(self.rect(750.0, 381.0, 220.0, 25.0),
            egui::Button::new("Change Parameters")).clicked()) {
            self.open_event(true);
        }
        if self.recording {
            self.label(ui, 510.0, 590.0, "Recording… press keys, Esc to finish", egui::Color32::YELLOW);
        }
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
            self.insert_key = e[1].to_string();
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

    fn background_texture(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        let name = TAB_FILES[self.tab];
        let key = format!("{name}_normal");
        let down_key = format!("{name}_down");
        // Composite normal + down-state tab/profile rects into a cached texture per (tab,profile).
        let cache_key = format!("comp_{}_{}", name, self.index);
        if let Some(t) = self.textures.get(&cache_key) {
            return t.clone();
        }
        let base = self.textures[&key].clone();
        let down = self.textures[&down_key].clone();
        // Rebuild composite on CPU from stored images is heavy; instead tint via second image draw in update.
        let _ = (base, down);
        self.textures[&key].clone()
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
            ctx.request_repaint_after(Duration::from_millis(16));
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
                self.save_macros();
            }
            if stop { self.recording = false; }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(egui::Color32::BLACK))
            .show(ctx, |ui| {
                let name = TAB_FILES[self.tab];
                let tex = self.textures[&format!("{name}_normal")].clone();
                ui.painter().image(tex.id(), self.rect(0.0, 0.0, 1024.0, 737.0),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)), egui::Color32::WHITE);
                // Down-state overlays for active tab + profile (draw down image clipped to rects).
                let down = self.textures[&format!("{name}_down")].clone();
                let tab_x = TAB_X[self.tab];
                ui.painter().image(down.id(), self.rect(tab_x - 66.0, 66.0, 140.0, 48.0),
                    egui::Rect::from_min_max(
                        egui::Pos2::new((tab_x - 66.0) / 1024.0, 66.0 / 737.0),
                        egui::Pos2::new((tab_x + 74.0) / 1024.0, 114.0 / 737.0)), egui::Color32::WHITE);
                let px = PROFILES_X[self.index];
                ui.painter().image(down.id(), self.rect(px - 33.0, 620.0, 66.0, 70.0),
                    egui::Rect::from_min_max(
                        egui::Pos2::new((px - 33.0) / 1024.0, 620.0 / 737.0),
                        egui::Pos2::new((px + 33.0) / 1024.0, 690.0 / 737.0)), egui::Color32::WHITE);
                // Drag region (top strip, excluding caption buttons).
                let drag = ui.interact(self.rect(0.0, 0.0, 930.0, 60.0), egui::Id::new("drag"), egui::Sense::drag());
                if drag.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                // Caption buttons: minimize / close (drawn glyphs over image).
                self.label(ui, 955.0, 22.0, "—", egui::Color32::GRAY);
                self.label(ui, 995.0, 22.0, "✕", egui::Color32::GRAY);
                if ui.put(self.rect(938.0, 5.0, 35.0, 35.0), invisible_btn()).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
                if ui.put(self.rect(977.0, 5.0, 38.0, 35.0), invisible_btn()).clicked() && !self.busy {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                for (i, x) in TAB_X.iter().enumerate() {
                    self.label(ui, *x, 89.0, TABS[i], egui::Color32::WHITE);
                    if ui.put(self.rect(x - 66.0, 66.0, 135.0, 46.0), invisible_btn()).clicked() && !self.busy {
                        self.tab = i;
                        self.open_menu = None;
                        self.recording = false;
                    }
                }
                for (i, x) in PROFILES_X.iter().enumerate() {
                    if ui.put(self.rect(x - 32.0, 621.0, 65.0, 67.0), invisible_btn()).clicked() && !self.busy {
                        if i != self.index {
                            self.index = i;
                            self.p = self.store.profiles[i].clone();
                            self.stage = self.p["DPI_LEVEL"] as usize;
                            self.notice = format!("Local profile {} · Apply to write to mouse", i + 1);
                        }
                    }
                }
                for (x, label) in [(465.0, "Import"), (516.0, "Export"), (564.0, "Reset"), (770.0, "Apply"), (920.0, "Cancel")] {
                    let (w, y, h) = if x < 650.0 { (47.0, 646.0, 67.0) } else { (134.0, 646.0, 41.0) };
                    let ty = if x < 650.0 { 704.0 } else { 668.0 };
                    self.label(ui, x, ty, label, egui::Color32::WHITE);
                    if ui.put(self.rect(x - w / 2.0, y, w, h), invisible_btn()).clicked() && !self.busy {
                        match label {
                            "Import" => self.import_profile(),
                            "Export" => self.export_profile(),
                            "Reset" => self.reset_profile(),
                            "Apply" => self.start_apply(),
                            _ => self.start_reload(),
                        }
                    }
                }
                let usb_text = if self.raw.is_some() { "USB connected" } else { "Reconnect" };
                let usb_col = if self.raw.is_some() { egui::Color32::from_rgb(101, 235, 204) } else { egui::Color32::from_rgb(255, 186, 186) };
                self.label(ui, 868.0, 166.0, usb_text, usb_col);
                if ui.put(self.rect(800.0, 148.0, 130.0, 36.0), invisible_btn()).clicked() && !self.busy {
                    self.start_reload();
                }
                self.label(ui, 962.0, 166.0, "English", egui::Color32::WHITE);
                match self.tab {
                    0 => self.draw_base(ui),
                    1 => self.draw_macros(ui),
                    2 => self.draw_advanced(ui),
                    _ => self.draw_led(ui),
                }
                if !self.busy && !self.notice.is_empty() {
                    self.label(ui, 510.0, 590.0, &self.notice, egui::Color32::from_rgb(255, 186, 186));
                    if ui.put(self.rect(290.0, 575.0, 445.0, 32.0), invisible_btn()).clicked() && !self.busy {
                        self.start_reload();
                    }
                }
                if self.busy {
                    // Modal loading overlay: dim the whole window, block input,
                    // and show a centred popup with spinner + status text.
                    let rect = ui.max_rect();
                    ui.painter().rect_filled(rect, 0.0, egui::Color32::from_black_alpha(185));
                    ui.interact(rect, egui::Id::new("busy_blocker"), egui::Sense::click());
                    let text = if self.notice.is_empty() { "Working…".to_string() } else { self.notice.clone() };
                    egui::Area::new(egui::Id::new("busy_popup"))
                        .fixed_pos(rect.center() - egui::vec2(180.0, 42.0))
                        .order(egui::Order::Foreground)
                        .show(ctx, |ui| {
                            egui::Frame::popup(ui.style())
                                .fill(egui::Color32::from_rgb(24, 24, 28))
                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(140, 30, 30)))
                                .show(ui, |ui| {
                                    ui.set_min_width(360.0);
                                    ui.horizontal(|ui| {
                                        ui.add(egui::Spinner::new().size(26.0));
                                        ui.label(egui::RichText::new(text).size(16.0));
                                    });
                                });
                        });
                }
            });
        self.draw_dialogs(ctx);
    }

    fn import_profile(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("VX9S JSON", &["json"]).pick_file() {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(mut p) = serde_json::from_str::<Profile>(&text) {
                    let mut merged = defaults();
                    merged.extend(p);
                    if validate(&merged).is_ok() {
                        self.p = merged;
                        self.stage = self.p["DPI_LEVEL"] as usize;
                    } else {
                        self.notice = "Invalid VX9S JSON profile".into();
                    }
                }
            }
        }
    }

    fn export_profile(&self) {
        if let Some(path) = rfd::FileDialog::new().set_file_name("vx9s-profile.json").save_file() {
            let _ = std::fs::write(&path, serde_json::to_string_pretty(&self.p).unwrap_or_default());
        }
    }

    fn draw_dialogs(&mut self, ctx: &egui::Context) {
        if let Some((op, sel, mut name)) = self.group_dialog.take() {
            let mut cancel = false;
            let mut confirm = false;
            egui::Modal::new(egui::Id::new("group_dialog")).show(ctx, |ui| {
                ui.heading(match op {
                    Edit::Create => "New group", Edit::Rename => "Rename group",
                    Edit::RenameMacro => "Rename macro",
                    Edit::Delete => "Delete group", _ => "Reset all groups",
                });
                if matches!(op, Edit::Create | Edit::Rename | Edit::RenameMacro) {
                    ui.text_edit_singleline(&mut name);
                } else {
                    if op == Edit::Delete { ui.label(format!("Group: {name}")); }
                    ui.label("Unassigned macros will be deleted. Assigned macros move to Recovered.");
                }
                ui.horizontal(|ui| {
                    confirm = ui.button("Confirm").clicked();
                    cancel = ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
                });
            });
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
            egui::Window::new("Colour").collapsible(false).resizable(false).show(ctx, |ui| {
                egui::color_picker::color_picker_color32(ui, &mut self.color_val, egui::color_picker::Alpha::Opaque);
                ui.horizontal(|ui| {
                    if ui.button("Apply").clicked() { apply = true; }
                    if ui.button("Cancel").clicked() { close = true; }
                });
            });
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
            egui::Window::new("Shortcut").collapsible(false).resizable(false).show(ctx, |ui| {
                for (b, name) in ["Ctrl", "Shift", "Alt", "Win"].iter().enumerate() {
                    ui.checkbox(&mut self.shortcut_mods[b], *name);
                }
                ui.horizontal(|ui| {
                    ui.label("Key:");
                    ui.text_edit_singleline(&mut self.shortcut_key);
                });
                ui.label("A–Z, 0–9, F1–F12, Enter, Esc, Backspace, Tab, Space");
                ui.label("Up, Down, Left, Right · Up to two modifiers");
                let valid = shortcut_vk(&self.shortcut_key).is_some()
                    && self.shortcut_mods.iter().filter(|m| **m).count() <= 2;
                ui.horizontal(|ui| {
                    if ui.add_enabled(valid, egui::Button::new("OK")).clicked() { apply = true; }
                    if ui.button("Cancel").clicked() { close = true; }
                });
            });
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
            let mut close = false;
            let mut apply = false;
            let editing = self.event_position == 3;
            let title = if editing { "Change Parameters" } else { "Insert Event" };
            egui::Window::new(title).collapsible(false).resizable(false).show(ctx, |ui| {
                if !editing && self.event_row.is_some() {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.event_position, 2, "Insert previous");
                        ui.radio_value(&mut self.event_position, 1, "Insert after");
                        ui.radio_value(&mut self.event_position, 0, "Append");
                    });
                }
                ui.horizontal(|ui| {
                    for (label, first, last) in [("Key / mouse", 0, 2), ("XY", 3, 6), ("DPI", 9, 10), ("LED", 13, 15),
                        ("Delay", DELAY_EDITOR, DELAY_EDITOR)] {
                        if ui.selectable_label((first..=last).contains(&self.event_action), label).clicked() {
                            self.event_action = if editing && first == 0 { 1 } else { first };
                        }
                    }
                });
                match self.event_action {
                    DELAY_EDITOR => { ui.label("Wait without sending a key or mouse action (1–10000 ms)."); }
                    3..=6 => {
                        ui.horizontal(|ui| {
                            ui.label("X");
                            ui.add(egui::DragValue::new(&mut self.motion.0).range(-32767..=32767));
                            ui.label("Y");
                            ui.add(egui::DragValue::new(&mut self.motion.1).range(-32767..=32767));
                        });
                    }
                    9 | 10 => {
                        ui.radio_value(&mut self.event_action, 9, "Set DPI");
                        ui.radio_value(&mut self.event_action, 10, "Restore previous DPI");
                        if self.event_action == 9 {
                            egui::ComboBox::from_label("DPI").selected_text(DPI_VALUES[(self.dpi_code - 1) as usize].to_string()).show_ui(ui, |ui| {
                                for (i, v) in DPI_VALUES.iter().enumerate() {
                                    ui.selectable_value(&mut self.dpi_code, i as u8 + 1, format!("{v} (code {})", i + 1));
                                }
                            });
                        }
                    }
                    13..=15 => {
                        ui.horizontal(|ui| {
                            for n in 0..3 { ui.radio_value(&mut self.event_action, 13 + n, format!("LED mode {}", n + 1)); }
                        });
                        ui.label("Only LED mode 1 plays on the device; modes 2-3 are ignored by the mouse firmware (physically verified).");
                        ui.horizontal(|ui| {
                            for (i, preset) in LED_PRESETS.iter().enumerate() {
                                if ui.button(format!("Preset {}", i + 1)).clicked() {
                                    self.led_params = LedProgram::parse(preset).unwrap();
                                }
                            }
                        });
                        let steps = &mut self.led_params.steps;
                        let len = steps.len();
                        let mut remove = None;
                        ui.label("Time is adjustable in 122 ms increments.");
                        egui::ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                            egui::Grid::new("led_steps").striped(true).show(ui, |ui| {
                                for label in ["Step", "Effect", "Color", "Time", ""] { ui.strong(label); }
                                ui.end_row();
                                for (i, step) in steps.iter_mut().enumerate() {
                                    ui.label((i+1).to_string());
                                    ui.add(egui::DragValue::new(&mut step.effect).range(0..=11).clamp_existing_to_range(false));
                                    if step.defined_color() {
                                        ui.label("Defined");
                                    } else {
                                        let mut color = step.color;
                                        if ui.add(egui::DragValue::new(&mut color).range(0..=255)).changed() {
                                            step.color = color;
                                        }
                                    }
                                    let mut ms = step.duration_ms();
                                    if ui.add(egui::DragValue::new(&mut ms).range(0..=31110).speed(122.).suffix(" ms")).changed() {
                                        step.ticks = ((ms + 61) / 122) as u8;
                                    }
                                    if ui.add_enabled(len > 1, egui::Button::new("Remove")).clicked() { remove = Some(i); }
                                    ui.end_row();
                                }
                            });
                        });
                        if let Some(i) = remove { steps.remove(i); }
                        if ui.add_enabled(steps.len() < 16, egui::Button::new("Add step")).clicked() {
                            steps.push(*steps.last().unwrap());
                        }
                    }
                    _ => {
                ui.horizontal(|ui| {
                    if !editing { ui.radio_value(&mut self.event_action, 0, "Press and release"); }
                    ui.radio_value(&mut self.event_action, 1, "Press Down");
                    ui.radio_value(&mut self.event_action, 2, "Release");
                });
                ui.horizontal(|ui| {
                    ui.label("Key (VK code, 240=Left,241=Right,242=Middle):");
                    ui.text_edit_singleline(&mut self.insert_key);
                });
                    }
                }
                ui.horizontal(|ui| {
                    ui.label("Delay ms:");
                    ui.text_edit_singleline(&mut self.insert_delay);
                });
                ui.horizontal(|ui| {
                    let valid = self.event_action != DELAY_EDITOR || self.insert_delay.trim().parse::<u16>()
                        .is_ok_and(|ms| (1..=10000).contains(&ms));
                    if ui.add_enabled(valid, egui::Button::new(if editing { "Save" } else { "Insert" })).clicked() { apply = true; }
                    if ui.button("Cancel").clicked() { close = true; }
                });
            });
            if apply {
                let key = if self.event_action > 2 { Ok(0) } else { self.insert_key.trim().parse::<u8>() };
                if let (Ok(code), Ok(delay)) = (key, self.insert_delay.trim().parse::<u16>()) {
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

fn shortcut_vk(text: &str) -> Option<i32> {
    (0..=255).find(|&vk| vx9s_standalone::vk_to_hid(vk).is_some()
        && shortcut_name(vk as u8).eq_ignore_ascii_case(text.trim()))
}

struct Hit;
impl egui::Widget for Hit {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let resp = ui.allocate_exact_size(ui.available_size(), egui::Sense::click()).1;
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            let pressed = resp.is_pointer_button_down_on();
            let fill = if pressed { egui::Color32::from_white_alpha(52) } else { egui::Color32::from_white_alpha(24) };
            let painter = ui.painter();
            painter.rect_filled(resp.rect, 4.0, fill);
            if !pressed {
                painter.rect_stroke(resp.rect, 4.0, egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(200, 60, 60, 160)), egui::StrokeKind::Inside);
            }
        }
        resp
    }
}

fn invisible_btn() -> Hit {
    Hit
}

fn main() -> eframe::Result {
    unsafe {
        let app_id: Vec<u16> = "VX9S.Standalone.Mouse\0".encode_utf16().collect();
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(app_id.as_ptr());
    }
    let icon = {
        let img = image::load_from_memory(include_bytes!("../assets/vx9s.png"))
            .expect("vx9s.png").to_rgba8();
        let (w, h) = img.dimensions();
        egui::IconData { rgba: img.into_raw(), width: w, height: h }
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1024.0, 737.0])
            .with_resizable(false)
            .with_decorations(false)
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "VX9S Standalone",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
