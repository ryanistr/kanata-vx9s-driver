use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub mod library;
pub mod events;

// Device blocks (8 bytes each) at feature-report addresses.
pub const ADDRESSES: [u16; 7] = [8, 16, 24, 32, 40, 48, 56];
pub type Blocks = BTreeMap<u16, [u8; 8]>;
pub const DPI: [u16; 17] = [200, 400, 600, 800, 1000, 1200, 1400, 1600, 1800, 2000, 2400, 3200,
    4000, 4800, 5600, 6400, 7200];
const CODES: [u8; 17] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 13, 14, 15, 16, 17, 18];
const SLOTS: [usize; 6] = [0, 2, 1, 5, 4, 3];
// INI/FUN code -> device code (block 8 low 5 bits).
fn ini_to_device(v: i32) -> Option<u8> {
    Some(match v {
        1..=6 => v as u8,
        12 => 7, 13 => 8, 14 => 9, 17 => 12, 16 => 11, 9 => 13, 10 => 14, 15 => 21, 18 => 20,
        19 => 23, 20 => 24, 21 => 25, 22 => 26,
        23..=32 => 15,
        _ => return None,
    })
}
fn device_to_ini(d: u8) -> i32 {
    match d {
        7 => 12, 8 => 13, 9 => 14, 12 => 17, 11 => 16, 21 => 15, 20 => 18,
        23 => 19, 24 => 20, 25 => 21, 26 => 22, 13 => 9,
        other => other as i32,
    }
}
pub fn is_preset(v: i32) -> bool { (33..=40).contains(&v) }
fn media_usage(v: i32) -> Option<u16> {
    Some(match v {
        23 => 0x0223, 24 => 0x0183, 25 => 0x018A, 26 => 0xE9, 27 => 0xEA,
        28 => 0xB6, 29 => 0xB5, 30 => 0xE2, 31 => 0xCD, 32 => 0x0192,
        _ => return None,
    })
}
pub fn vk_to_hid(vk: i32) -> Option<u8> {
    Some(match vk {
        0x41..=0x5A => (vk - 0x41 + 4) as u8,
        0x30 => 0x27,
        0x31..=0x39 => (vk - 0x31 + 0x1E) as u8,
        0x70..=0x7B => (vk - 0x70 + 58) as u8,
        0x0D => 40, 0x1B => 41, 0x08 => 42, 0x09 => 43, 0x20 => 44,
        0x26 => 82, 0x28 => 81, 0x25 => 80, 0x27 => 79,
        0xA2 => 0xE0, 0xA0 => 0xE1, 0xA4 => 0xE2, 0x5B => 0xE3,
        0xA3 => 0xE4, 0xA1 => 0xE5, 0xA5 => 0xE6, 0x5C => 0xE7,
        _ => return None,
    })
}
fn hid_to_vk(h: u8) -> i32 {
    match h {
        4..=29 => 0x41 + (h - 4) as i32,
        0x27 => 0x30,
        0x1E..=0x26 => 0x31 + (h - 0x1E) as i32,
        58..=69 => 0x70 + (h - 58) as i32,
        40 => 0x0D, 41 => 0x1B, 42 => 0x08, 43 => 0x09, 44 => 0x20,
        82 => 0x26, 81 => 0x28, 80 => 0x25, 79 => 0x27,
        _ => 0,
    }
}
fn entry_addr(slot: usize) -> u16 { 160 + 10 * slot as u16 }
fn read_entry(raw: &Blocks, slot: usize) -> Option<[u8; 16]> {
    let addr = entry_addr(slot) as usize;
    let mut out = [0u8; 16];
    for (j, byte) in out.iter_mut().enumerate() {
        let a = addr + j;
        *byte = raw.get(&(a as u16 / 8 * 8))?[a % 8];
    }
    Some(out)
}
fn write_bytes(out: &mut Blocks, start: u16, data: &[u8]) -> Result<()> {
    for (j, byte) in data.iter().enumerate() {
        let a = start + j as u16;
        out.get_mut(&(a / 8 * 8)).context("Missing device block")?[usize::from(a % 8)] = *byte;
    }
    Ok(())
}
fn read_stream(out: &Blocks, start: u16, len: usize) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    let mut a = start;
    while ((a - start) as usize) < len {
        data.extend_from_slice(block(out, a)?);
        a += 8;
    }
    data.truncate(len);
    Ok(data)
}
fn adjust_tails(out: &mut Blocks, delta: i32) {
    fn word(out: &Blocks, addr: u16, off: usize) -> i32 {
        out[&addr][off] as i32 | ((out[&addr][off + 1] as i32) << 8)
    }
    fn set_word(out: &mut Blocks, addr: u16, off: usize, v: i32) {
        out.get_mut(&addr).unwrap()[off] = (v & 0xff) as u8;
        out.get_mut(&addr).unwrap()[off + 1] = ((v >> 8) & 0xff) as u8;
    }
    if out.contains_key(&110) { let v = word(out, 110, 0) + delta; set_word(out, 110, 0, v); }
    if out.contains_key(&112) {
        for off in [0usize, 2, 4] { let v = word(out, 112, off) + delta; set_word(out, 112, off, v); }
    }
    if out.contains_key(&120) { let v = word(out, 120, 1) + delta; set_word(out, 120, 1, v); }
}
fn action_address(entry: &[u8]) -> Result<u16> {
    let addr = u16::from_le_bytes([entry[5], entry[6] & 0x3f]);
    ensure!((1024..1280).contains(&addr) && addr % 8 == 0, "Invalid action address");
    Ok(addr)
}
const TERMINATOR: [u8; 8] = [1, 0, 0x9b, 4, 0x7f, 0, 0x14, 4];
fn stream_bytes(out: &Blocks) -> Result<(Vec<u8>, usize)> {
    let len = block(out, 352)?[3] as usize;
    ensure!(len % 8 == 0, "Invalid action length");
    let data = read_stream(out, 1024, len + 8)?;
    ensure!(data[len..] == TERMINATOR, "Missing action terminator");
    Ok((data, len))
}
fn insert_stream(out: &mut Blocks, body: &[u8]) -> Result<()> {
    let (stream, idx) = stream_bytes(out)?;
    let mut new = stream[..idx].to_vec();
    new.extend_from_slice(body);
    new.extend_from_slice(&stream[idx..]);
    let mut a = 1024u16;
    while (a as usize) < 1024 + new.len() {
        out.entry(a).or_insert([0; 8]);
        a += 8;
    }
    write_bytes(out, 1024, &new)?;
    adjust_tails(out, body.len() as i32);
    Ok(())
}
fn remove_stream(out: &mut Blocks, length: usize) -> Result<()> {
    if length == 0 { return Ok(()); }
    let (stream, idx) = stream_bytes(out)?;
    ensure!(length <= idx, "Invalid action stream length");
    let mut new = stream[..idx - length].to_vec();
    new.extend_from_slice(&stream[idx..]);
    write_bytes(out, 1024, &new)?;
    let old_len = idx + 8;
    if old_len > new.len() {
        let start = 1024 + new.len() as u16;
        let pad: Vec<u8> = (start..start + (old_len - new.len()) as u16)
            .map(|a| if (a - 1024) % 2 == 0 { 0x7f } else { 0 })
            .collect();
        write_bytes(out, start, &pad)?;
    }
    adjust_tails(out, -(length as i32));
    Ok(())
}
pub type MacroSpec = (Vec<events::Event>, u8, u8);
pub type MacroMap = BTreeMap<usize, MacroSpec>;

fn relocate_macro(body: &mut [u8], count: usize, old: usize, new: usize) -> Result<()> {
    let mut pos = 2;
    for _ in 0..count {
        let code = *body.get(pos + 1).context("Truncated macro")?;
        pos += 2;
        if code == 0xf9 {
            let pair = body.get(pos..pos+2).context("Missing LED pointer")?;
            let ptr = u16::from_le_bytes([pair[0], pair[1]]) as usize;
            let rel = (ptr & 0x3fff).checked_sub(old).context("Invalid LED address")?;
            ensure!(rel < body.len() && rel % 8 == 0, "LED table outside macro");
            let moved = (ptr & 0xc000) | (new + rel);
            body[pos..pos+2].copy_from_slice(&(moved as u16).to_le_bytes());
        }
        pos += match code { 0xf6 => 4, 0xf8 | 0xf9 => 2, _ => 0 };
        ensure!(pos <= body.len(), "Truncated macro parameters");
    }
    Ok(())
}

fn apply_action(out: &mut Blocks, slot: usize, new: i32,
                macro_events: &MacroMap) -> Result<()> {
    let addr = entry_addr(slot);
    if let Some(usage) = media_usage(new) {
        // The vendor overwrites eight bytes for media, retaining the slot's trailing flags.
        let entry = [0, 0, 0xff, (usage & 0xff) as u8, (usage >> 8) as u8, 0, 4, 0];
        write_bytes(out, addr, &entry)?;
    } else if new >= 4096 {
        let mods = (new >> 8) & 15;
        let vk = new & 0xff;
        let hid = vk_to_hid(vk).context("Unsupported shortcut key")?;
        let mut usages: Vec<u8> = (0..4).filter(|b| (mods >> b) & 1 == 1).map(|b| 0xE0 + b as u8).collect();
        usages.push(hid);
        ensure!(usages.len() <= 3, "Shortcut uses at most two modifiers");
        let offset = block(out, 352)?[3];
        ensure!(offset <= 240, "Action table full");
        let entry = [0, 0x80 | usages.len() as u8, 0xff, 0xb7, 0, offset, 4, 0, 0x80, 0];
        write_bytes(out, addr, &entry)?;
        let mut body = [0u8; 8];
        body[0] = 1;
        for (j, u) in usages.iter().enumerate() {
            body[2 + 2 * j] = 0x84;
            body[3 + 2 * j] = *u;
        }
        insert_stream(out, &body)?;
        out.get_mut(&352).unwrap()[3] += 8;
    } else if new == 9 || is_preset(new) {
        let (owned, mode, times) = if new == 9 {
            let (e, m, t) = macro_events.get(&slot).context("Macro events not supplied")?;
            (e.clone(), *m, *t)
        } else { (events::preset_events(new).context("Unknown preset function")?, 0, 1) };
        let events = &owned;
        ensure!(mode <= 2, "Unsupported macro playback mode");
        let hold = mode == 2;
        let count = if mode == 0 { times.max(1) } else { 1 };
        let (_, offset) = stream_bytes(out)?;
        let (body, last_index) = events::compile(events, count, 1024 + offset)?;
        ensure!(offset + body.len() <= 255, "Macro body too large");
        let entry = [0, last_index as u8 | if hold { 0x80 } else { 0 }, 0xff, 0, 0, offset as u8,
            if mode == 1 { 0x84 } else { 0x04 }, 0, 0x0a, 0];
        write_bytes(out, addr, &entry)?;
        insert_stream(out, &body)?;
        if let Some(b) = out.get_mut(&352) { b[3] = b[3].saturating_add(body.len() as u8); }
    } else {
        write_bytes(out, addr, &[0; 10])?;
    }
    Ok(())
}
fn decode_media(raw: &Blocks, slot: usize) -> i32 {
    if let Some(entry) = read_entry(raw, slot) {
        if entry[2] == 0xff {
            let usage = entry[3] as u16 | ((entry[4] as u16) << 8);
            for k in [23, 24, 25, 26, 27, 28, 29, 30, 31, 32] {
                if media_usage(k) == Some(usage) { return k; }
            }
        }
    }
    26
}
fn decode_shortcut(raw: &Blocks, slot: usize) -> Result<i32> {
    let metadata = read_entry(raw, slot).context("Missing shortcut entry")?;
    let addr = action_address(&metadata)?;
    ensure!(addr < 1024 + block(raw,352)?[3] as u16, "Shortcut outside action table");
    let entry = block(raw, addr)?;
    let mut usages = Vec::new();
    for j in (2..8).step_by(2) {
        if entry[j] == 0x84 && entry[j + 1] != 0 { usages.push(entry[j + 1]); }
    }
    let mut mods = 0;
    for b in 0..4 { if usages.contains(&(0xE0 + b)) { mods |= 1 << b; } }
    let keys: Vec<u8> = usages.iter().copied().filter(|u| !(0xE0..=0xE3).contains(u)).collect();
    let vk = keys.last().map(|u| hid_to_vk(*u)).unwrap_or(0);
    ensure!(vk != 0 && keys.len() == 1 && usages.len() == (metadata[1] & 127) as usize,
        "Invalid shortcut body");
    Ok(4096 | (mods << 8) | vk)
}

pub type Profile = BTreeMap<String, i32>;

// Vendor picker (0x423f80) and preview (0x416b75) use inverted 4-bit channels.
pub fn device_channel(rgb: u8) -> i32 { i32::from((255 - rgb) >> 4) }
pub fn display_channel(raw: i32) -> u8 { 255 - 16 * raw.clamp(0, 15) as u8 }
#[derive(Clone, Serialize, Deserialize)]
pub struct Store {
    pub active: usize,
    pub profiles: [Profile; 4],
}
impl Default for Store {
    fn default() -> Self {
        Self { active: 0, profiles: std::array::from_fn(|_| defaults()) }
    }
}

pub fn defaults() -> Profile {
    let mut p = Profile::from([
        ("DPI_SPEED".into(), 6), ("WHEEL_SPEED".into(), 6), ("FIRE_TIME".into(), 151),
        ("DPI_LEVEL".into(), 0), ("LED_TYPE".into(), 7), ("LED_CYCTIME".into(), 3),
        ("LED_BRIGHT".into(), 0), ("LED_FEATURE_SYMMETRY".into(), 0),
        ("LED_FEATURE_DIREC".into(), 0), ("LED_FEATURE_SCOLOR".into(), 0),
        ("CYC_7COL_EN".into(), 127), ("LED_USER_COLOR".into(), 1),
    ]);
    for i in 0..6 {
        p.insert(format!("K{i}"), [1, 3, 2, 6, 5, 4][i]);
        p.insert(format!("MACRO{i}"), -1);
        p.insert(format!("LED_REACT_EN{i}"), 1);
        p.insert(format!("LED_REACT_TYPE{i}"), 0);
        p.insert(format!("DPI_SET{i}"), [1, 3, 5, 10, 11, 13][i]);
        p.insert(format!("DPI_SET_EN{i}"), 1);
        let (r, g, b) = [(0, 15, 15), (15, 0, 15), (15, 15, 0), (0, 0, 15), (0, 15, 0), (0, 0, 0)][i];
        p.insert(format!("DPI{i}_R"), r);
        p.insert(format!("DPI{i}_G"), g);
        p.insert(format!("DPI{i}_B"), b);
    }
    for i in 0..7 {
        let (r, g, b) = [(0, 1, 15), (15, 8, 0), (0, 15, 8), (15, 0, 11), (0, 15, 15), (15, 0, 0),
            (8, 15, 0)][i];
        p.insert(format!("LED_USER{i}_R"), r);
        p.insert(format!("LED_USER{i}_G"), g);
        p.insert(format!("LED_USER{i}_B"), b);
    }
    p
}


fn in_range(p: &Profile, key: &str, lo: i32, hi: i32) -> bool {
    p.get(key).is_some_and(|v| (lo..=hi).contains(v))
}

pub fn validate(p: &Profile) -> Result<()> {
    let schema = defaults();
    ensure!(p.keys().all(|k| schema.contains_key(k))
        && schema.keys().all(|k| k.starts_with("LED_REACT_") || p.contains_key(k)),
        "Invalid profile fields");
    ensure!(in_range(p, "DPI_SPEED", 1, 11) && in_range(p, "WHEEL_SPEED", 1, 11), "Pointer or scroll speed out of range");
    ensure!(in_range(p, "FIRE_TIME", 8, 300), "FIRE_TIME");
    ensure!(in_range(p, "DPI_LEVEL", 0, 5), "DPI_LEVEL");
    ensure!(in_range(p, "LED_TYPE", 0, 13), "LED_TYPE");
    ensure!(in_range(p, "LED_CYCTIME", 0, 5), "LED_CYCTIME");
    ensure!(in_range(p, "LED_BRIGHT", 0, 6), "LED_BRIGHT");
    ensure!(in_range(p, "LED_FEATURE_SYMMETRY", 0, 1), "Symmetry");
    ensure!(in_range(p, "LED_FEATURE_DIREC", 0, 3), "Direction");
    ensure!(in_range(p, "LED_FEATURE_SCOLOR", 0, 1), "Single colour");
    ensure!(in_range(p, "CYC_7COL_EN", 0, 127), "Colour mask");
    ensure!(in_range(p, "LED_USER_COLOR", 0, 1), "User colour");
    for i in 0..6 {
        let kv = p[&format!("K{i}")];
        // Profiles saved before Button Response support omit both fields.
        for (prefix, max) in [("LED_REACT_EN", 1), ("LED_REACT_TYPE", 3)] {
            if let Some(&v) = p.get(&format!("{prefix}{i}")) {
                ensure!((0..=max).contains(&v), "Invalid {prefix}{i}");
            }
        }
        ensure!(ini_to_device(kv).is_some() || is_preset(kv) || (kv >= 4096 && vk_to_hid(kv & 0xff).is_some()), "Button assignment");
        ensure!(in_range(p, &format!("DPI_SET{i}"), 0, 16), "DPI stage");
        ensure!(in_range(p, &format!("DPI_SET_EN{i}"), 0, 1), "DPI enable");
        for c in ['R', 'G', 'B'] {
            ensure!(in_range(p, &format!("DPI{i}_{c}"), 0, 15), "DPI colour");
        }
    }
    for i in 0..7 {
        for c in ['R', 'G', 'B'] {
            ensure!(in_range(p, &format!("LED_USER{i}_{c}"), 0, 15), "LED colour");
        }
    }
    for i in 0..6 {
        ensure!(in_range(p, &format!("MACRO{i}"), -1, 255), "Macro index");
        ensure!(p[&format!("K{i}")] != 9 || p[&format!("MACRO{i}")] >= 0, "Assign a macro to macro buttons");
    }
    ensure!((0..6).any(|i| p[&format!("K{i}")] == 1), "Keep a Left Click binding");
    ensure!((0..6).any(|i| p[&format!("DPI_SET_EN{i}")] == 1), "Enable at least one stage");
    Ok(())
}

fn block<'a>(raw: &'a Blocks, addr: u16) -> Result<&'a [u8; 8]> {
    raw.get(&addr).context("Missing device block")
}

pub fn decode(raw: &Blocks, p: &mut Profile) -> Result<()> {
    let b8 = block(raw, 8)?;
    let b16 = block(raw, 16)?;
    let b24 = block(raw, 24)?;
    for (i, &slot) in SLOTS.iter().enumerate() {
        let device = b8[slot] & 0x1f;
        p.insert(format!("LED_REACT_EN{i}"), ((b8[slot] >> 5) & 1) as i32);
        p.insert(format!("LED_REACT_TYPE{i}"), (b8[slot] >> 6) as i32);
        let mut kv = if device == 15 { decode_media(raw, slot) }
            else if device == 14 {
                if read_entry(raw, slot).is_some_and(|e| e[3] == 0xb7) { decode_shortcut(raw, slot)? } else { 9 }
            }
            else { device_to_ini(device) };
        if kv == 9 {
            if let (Some(entry), Ok((stream, _))) = (read_entry(raw, slot), stream_bytes(raw)) {
                if let Ok(addr) = action_address(&entry) {
                    let start = (addr - 1024) as usize;
                    for code in 33..=40 {
                        let evs = events::preset_events(code).unwrap();
                        if let Ok((body, _)) = events::compile(&evs, 1, addr as usize) {
                            if stream.get(start..start + body.len()) == Some(body.as_slice()) { kv = code; break; }
                        }
                    }
                }
            }
        }
        p.insert(format!("K{i}"), kv);
        if kv == 9 && p[&format!("MACRO{i}")] < 0 {
            p.insert(format!("MACRO{i}"), 0);
        }
        let low = (b16[5 + i / 2] >> (4 - 4 * (i % 2))) & 15;
        let code = low | (((b16[3] >> i) & 1) << 4);
        let level = CODES.iter().position(|v| *v == code).context("Unknown DPI code")?;
        p.insert(format!("DPI_SET{i}"), level as i32);
        p.insert(format!("DPI_SET_EN{i}"), ((b24[1] >> i) & 1) as i32);
    }
    p.insert("DPI_LEVEL".into(), (b24[0] & 7) as i32);
    p.insert("FIRE_TIME".into(), ((b24[2] as i32) | ((b24[3] as i32) << 8)) * 8);
    let mode_byte = b24[4];
    if mode_byte & 7 == 7 {
        p.insert("LED_TYPE".into(), 13);
        p.insert("LED_CYCTIME".into(), 0);
    } else if mode_byte & 8 != 0 {
        p.insert("LED_TYPE".into(), 12);
        p.insert("LED_CYCTIME".into(), (mode_byte & 7) as i32);
    } else {
        let internal = ((mode_byte >> 4) & 7) as i32;
        let mode = if raw.get(&48).is_some_and(|b| (b[3] & 0x80) != 0) { internal + 8 } else { internal };
        p.insert("LED_TYPE".into(), mode);
        p.insert("LED_CYCTIME".into(), (mode_byte & 7) as i32);
    }
    p.insert("CYC_7COL_EN".into(), (b24[5] & 0x7f) as i32);
    p.insert("LED_USER_COLOR".into(), ((b24[5] >> 7) & 1) as i32);
    if [32u16, 40, 48].iter().all(|a| raw.contains_key(a)) {
        for i in 0..6 {
            for (comp, name) in ['R', 'G', 'B'].iter().enumerate() {
                let k = i * 3 + comp;
                let byte = raw[&[32u16, 40, 48][k / 8]][k % 8];
                p.insert(format!("DPI{i}_{name}"), (byte & 15) as i32);
                p.insert(format!("LED_USER{i}_{name}"), ((byte >> 4) & 15) as i32);
            }
        }
    }
    if let Some(b56) = raw.get(&56) {
        p.insert("LED_FEATURE_SCOLOR".into(), ((b56[2] >> 7) & 1) as i32);
        p.insert("LED_FEATURE_SYMMETRY".into(), ((b56[2] >> 6) & 1) as i32);
        p.insert("LED_FEATURE_DIREC".into(), ((b56[2] >> 4) & 3) as i32);
        p.insert("LED_BRIGHT".into(), ((b56[7] >> 4) & 7) as i32);
        p.insert("LED_USER6_R".into(), ((b56[6] >> 4) & 15) as i32);
        p.insert("LED_USER6_G".into(), (b56[6] & 15) as i32);
        p.insert("LED_USER6_B".into(), (b56[7] & 15) as i32);
    }
    validate(p)
}

pub fn encode(raw: &Blocks, changes: &Profile) -> Result<Blocks> {
    encode_with_macros(raw, changes, &BTreeMap::new())
}

pub fn encode_with_macros(raw: &Blocks, changes: &Profile,
                          macro_events: &MacroMap) -> Result<Blocks> {
    // `changes` is a full desired profile in this port; callers diff beforehand.
    let mut current = defaults();
    decode(raw, &mut current)?;
    let mut out: Blocks = raw.clone();
    validate(changes)?;
    let mut changed_slots: Vec<(usize, usize, i32)> = Vec::new();
    for (i, &slot) in SLOTS.iter().enumerate() {
        let new = changes[&format!("K{i}")];
        let mut changed_k = new != current[&format!("K{i}")];
        if !changed_k && new == 9 {
            if let Some((events, mode, times)) = macro_events.get(&slot) {
                let e = read_entry(raw, slot).context("Missing macro entry")?;
                let addr = u16::from_le_bytes([e[5], e[6] & 0x3f]) as usize;
                let offset = addr.checked_sub(1024).context("Invalid macro address")?;
                let (body, n) = events::compile(events, if *mode == 0 { *times } else { 1 }, addr)?;
                let (stream, _) = stream_bytes(raw)?;
                changed_k = stream.get(offset..offset + body.len()) != Some(body.as_slice())
                    || e[1] != (n as u8 | if *mode == 2 { 128 } else { 0 })
                    || (e[6] & 128 != 0) != (*mode == 1);
            }
        }
        let hold_mode = new == 9 && macro_events.get(&slot).is_some_and(|m| m.1 == 2);
        let device = if new >= 4096 { 14 }
            else if new == 9 || is_preset(new) { if hold_mode { 14 } else { 13 } }
            else { ini_to_device(new).context("Unsupported button function")? };
        ensure!(new >= 4096 || is_preset(new) || media_usage(new).is_some() || ini_to_device(new).is_some(), "Unsupported button function");
        if [23, 24, 25, 32].contains(&new) && media_usage(new).is_none() {
            bail!("Unsupported media function yet");
        }
        // Vendor Apply (0x42ec73..0x42ecaa): type << 6 + enabled << 5 + action.
        let button = &mut out.get_mut(&8).unwrap()[slot];
        if let Some(&enabled) = changes.get(&format!("LED_REACT_EN{i}")) {
            *button = (*button & !0x20) | ((enabled as u8) << 5);
        }
        if let Some(&effect) = changes.get(&format!("LED_REACT_TYPE{i}")) {
            *button = (*button & 0x3f) | ((effect as u8) << 6);
        }
        if changed_k {
            *button = (*button & 0xe0) | device;
            changed_slots.push((slot, i, new));
        }
        let code = CODES[changes[&format!("DPI_SET{i}")] as usize];
        let shift = 4 - 4 * (i % 2);
        let n = 5 + i / 2;
        let b = out.get_mut(&16).unwrap();
        b[n] = (b[n] & !(15 << shift)) | ((code & 15) << shift);
        b[3] = (b[3] & !(1 << i)) | ((code >> 4) << i);
        let b = out.get_mut(&24).unwrap();
        b[1] = (b[1] & !(1 << i)) | ((changes[&format!("DPI_SET_EN{i}")] as u8) << i);
    }
    let has_body = |v: i32| v == 9 || v >= 4096 || is_preset(v);
    let rebuild = changed_slots.iter().any(|&(_, i, new)|
        has_body(new) || has_body(current[&format!("K{i}")]));
    for &(slot, i, new) in &changed_slots {
        if !has_body(new) && (media_usage(new).is_some() || media_usage(current[&format!("K{i}")]).is_some()
            || has_body(current[&format!("K{i}")])) {
            apply_action(&mut out, slot, new, macro_events)?;
        }
    }
    if rebuild {
        let (original, len) = stream_bytes(raw)?;
        let mut starts = BTreeMap::new();
        for (i, &slot) in SLOTS.iter().enumerate() {
            if has_body(current[&format!("K{i}")]) {
                let entry = read_entry(raw, slot).context("Missing action metadata")?;
                let start = (action_address(&entry)? - 1024) as usize;
                ensure!(start < len && starts.insert(start, slot).is_none(), "Overlapping or invalid action bodies");
            }
        }
        ensure!(len == 0 || starts.contains_key(&0), "Unrecognized action stream");
        remove_stream(&mut out, len)?;
        out.get_mut(&352).unwrap()[3] = 0;
        // Repack once in hardware slot order. Preserve macros not supplied by the caller.
        for slot in 0..6 {
            let i = SLOTS.iter().position(|&s| s == slot).unwrap();
            let new = changes[&format!("K{i}")];
            if !has_body(new) { continue; }
            if new == 9 && !macro_events.contains_key(&slot) && current[&format!("K{i}")] == 9 {
                let mut e = read_entry(raw, slot).context("Missing macro metadata")?;
                let start = (action_address(&e)? - 1024) as usize;
                let end = starts.range(start+1..).next().map_or(len, |(&n,_)| n);
                let mut body = original[start..end].to_vec();
                let offset = out[&352][3] as usize;
                ensure!(offset + body.len() <= 255, "Action table full");
                relocate_macro(&mut body, (e[1] & 127) as usize, 1024 + start, 1024 + offset)?;
                e[5] = offset as u8;
                write_bytes(&mut out, entry_addr(slot), &e[..10])?;
                insert_stream(&mut out, &body)?;
                out.get_mut(&352).unwrap()[3] += body.len() as u8;
            } else {
                apply_action(&mut out, slot, new, macro_events)?;
            }
        }
        let last = 1072.max(1024 + out[&352][3] as u16);
        out.retain(|&addr, _| addr <= last || addr >= 2048);
    }
    // Media consumes no body. Its pointer is the next body's start, or the terminator.
    if !changed_slots.is_empty() {
        let mut cursor = 1024 + u16::from(block(&out, 352)?[3]);
        for slot in (0..6).rev() {
            match out[&8][slot] & 31 {
                13 | 14 => cursor = action_address(&read_entry(&out, slot).context("Missing action")?)?,
                15 => write_bytes(&mut out, entry_addr(slot) + 5, &cursor.to_le_bytes())?,
                _ => {}
            }
        }
    }
    {
        let b = out.get_mut(&24).unwrap();
        ensure!((0..6).contains(&(changes["DPI_LEVEL"])), "DPI_LEVEL");
        b[0] = 0x18 + changes["DPI_LEVEL"] as u8;
        let word = (changes["FIRE_TIME"] / 8) as u16;
        b[2] = (word & 0xff) as u8;
        b[3] = (word >> 8) as u8;
    }
    // Lighting mode/speed.
    {
        let mode = changes["LED_TYPE"];
        let speed = changes["LED_CYCTIME"];
        if mode == 13 {
            let cur = raw[&24][4];
            out.get_mut(&24).unwrap()[4] = (cur & 0x70) | 0x80 | 7;
        } else {
            ensure!((0..=5).contains(&speed), "LED_CYCTIME");
            let b48 = out.get_mut(&48).context("Missing block 48")?;
            let byte = if mode == 12 {
                b48[3] &= 0x7f;
                0x80 | 0x10 | 0x08 | speed as u8
            } else if mode >= 8 {
                b48[3] |= 0x80;
                0x80 | (((mode & 7) as u8) << 4) | speed as u8
            } else {
                b48[3] &= 0x7f;
                0x80 | ((mode as u8) << 4) | speed as u8
            };
            out.get_mut(&24).unwrap()[4] = byte;
        }
    }
    {
        let b = out.get_mut(&24).unwrap();
        b[5] = (b[5] & 0x80) | (changes["CYC_7COL_EN"] as u8);
        b[5] = (b[5] & 0x7f) | ((changes["LED_USER_COLOR"] as u8) << 7);
    }
    for i in 0..6 {
        for (comp, name) in ['R', 'G', 'B'].iter().enumerate() {
            let k = (i * 3 + comp) as u8;
            let addr = [32u16, 40, 48][(k / 8) as usize];
            out.get_mut(&addr).context("Missing colour block")?[usize::from(k % 8)] =
                (((changes[&format!("LED_USER{i}_{name}")] & 15) as u8) << 4)
                    | (changes[&format!("DPI{i}_{name}")] as u8 & 15);
        }
    }
    {
        let b = out.get_mut(&56).context("Missing block 56")?;
        b[6] = (((changes["LED_USER6_R"] & 15) as u8) << 4) | (changes["LED_USER6_G"] as u8 & 15);
        b[7] = (b[7] & 0xf0) | (changes["LED_USER6_B"] as u8 & 15);
        b[2] = (b[2] & 0x8f)
            | ((changes["LED_FEATURE_SCOLOR"] as u8) << 7)
            | ((changes["LED_FEATURE_SYMMETRY"] as u8) << 6)
            | (((changes["LED_FEATURE_DIREC"] & 3) as u8) << 4);
        b[7] = (b[7] & 0x0f) | (((changes["LED_BRIGHT"] & 7) as u8) << 4);
    }
    let left = (0..6).any(|i| out[&8][SLOTS[i]] & 0x1f == 1);
    let any_stage = out[&24][1] & 63 != 0;
    ensure!(left && any_stage, "Keep Left Click and a DPI stage");
    if out.contains_key(&104) && out.contains_key(&110) {
        let v = [out[&110][0], out[&110][1]];
        out.get_mut(&104).unwrap()[6..8].copy_from_slice(&v);
    }
    if out.contains_key(&110) && out.contains_key(&112) {
        let v: [u8; 6] = out[&112][0..6].try_into().unwrap();
        out.get_mut(&110).unwrap()[2..8].copy_from_slice(&v);
    }
    if out.contains_key(&120) && out.contains_key(&127) {
        let v = out[&127][0];
        out.get_mut(&120).unwrap()[7] = v;
    }
    Ok(out)
}

pub fn packet(op: u8, index: u8, address: u16, value: u8, last: u8) -> [u8; 8] {
    [7, 0x18, op, index, (address & 0xff) as u8, (address >> 8) as u8, value, last]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base() -> Blocks {
        let mut b: Blocks = Blocks::from([
            (8, [33, 34, 35, 36, 37, 38, 0, 0]),
            (16, [0, 0, 0, 0, 8, 0x24, 0x6c, 0xdf]),
            (24, [0x19, 0x3f, 0x12, 0, 0xe0, 0xff, 7, 0]),
            (32, [0x00, 0x1f, 0xff, 0xff, 0x80, 0x0f, 0x0f, 0xff]),
            (40, [0x80, 0xf0, 0x00, 0xbf, 0x00, 0xff, 0xf0, 0xf0]),
            (48, [0x00, 0x00, 0xff, 0x3f, 0, 0, 0, 0]),
            (56, [0, 0, 0x44, 0, 0, 0, 0x8f, 0]),
            (104, [0, 0, 0, 0, 0, 0, 8, 4]),
            (110, [8, 4, 0x10, 4, 0x18, 4, 0x20, 4]),
            (112, [0x10, 4, 0x18, 4, 0x20, 4, 0, 0x71]),
            (120, [0, 0x28, 4, 0xa0, 0x8f, 0x56, 8, 0]),
            (127, [0; 8]),
            (344, [0, 0, 0, 0, 0, 0, 0, 3]),
            (352, [0xff, 0, 0, 0, 4, 0, 0x0a, 0]),
            (1024, [1, 0, 0x9b, 4, 0x7f, 0, 0x14, 4]),
        ]);
        for a in (152..720).step_by(8) { b.entry(a).or_insert([0; 8]); }
        for a in (1032..1072).step_by(8) { b.entry(a).or_insert([0x7f, 0, 0x7f, 0, 0x7f, 0, 0x7f, 0]); }
        b
    }
    #[test]
    fn vendor_baseline() {
        let b = base();
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        assert_eq!(p["LED_TYPE"], 6);
        assert_eq!(p["FIRE_TIME"], 144);
        assert_eq!(p["DPI_LEVEL"], 1);
        assert_eq!(p["LED_USER1_G"], 8);
        assert_eq!(p["DPI2_B"], 0);
        assert_eq!(p["LED_USER6_R"], 8);
        // defaults() FIRE_TIME is the INI value 151; device stores trunc(/8).
        p.insert("FIRE_TIME".into(), 151);
        assert_eq!(encode(&b, &p).unwrap(), b);
    }
    #[test]
    fn digit_hid_usages() {
        assert_eq!(vk_to_hid(0x31).unwrap(), 0x1E);
        assert_eq!(vk_to_hid(0x39).unwrap(), 0x26);
        assert_eq!(vk_to_hid(0x30).unwrap(), 0x27);
        for vk in 0x30..=0x39 {
            assert_eq!(hid_to_vk(vk_to_hid(vk).unwrap()), vk);
        }
    }
    #[test]
    fn all_modes() {
        let b = base();
        let expect = [0x80u8, 0x90, 0xa0, 0xb0, 0xc0, 0xd0, 0xe0, 0xf0, 0x80, 0x90, 0xa0, 0xb0, 0x98, 0xe7];
        for mode in 0..14 {
            let mut p = defaults();
            decode(&b, &mut p).unwrap();
            p.insert("LED_TYPE".into(), mode);
            p.insert("LED_CYCTIME".into(), 0);
            let out = encode(&b, &p).unwrap();
            assert_eq!(out[&24][4], expect[mode as usize], "mode {mode}");
            assert_eq!(out[&48][3] & 0x80 != 0, (8..=11).contains(&mode), "mode {mode}");
            let mut back = defaults();
            decode(&out, &mut back).unwrap();
            assert_eq!(back["LED_TYPE"], mode, "mode {mode}");
        }
    }
    #[test]
    fn preset_functions_round_trip_with_vendor_bodies() {
        let b = base();
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        p.insert("K4".into(), 33);
        let out = encode(&b, &p).unwrap();
        assert_eq!(out[&8][4] & 31, 13);
        let mut body = out[&1024].to_vec();
        body.extend(out[&1032]);
        assert_eq!(&body[..16], &[1,0,0xe0,0xe0,0x7f,0x00,0xda,0x06,0x26,0x06,0x14,0xe0,0,0,0,0]);
        assert_eq!(read_entry(&out, 4).unwrap()[1], 5);
        let mut back = defaults();
        decode(&out, &mut back).unwrap();
        assert_eq!(back["K4"], 33);
        back.insert("K4".into(), 38);
        let out2 = encode(&out, &back).unwrap();
        let mut back2 = defaults();
        decode(&out2, &mut back2).unwrap();
        assert_eq!(back2["K4"], 38);
        assert_eq!(out2[&352][3], 16);
    }
    #[test]
    fn extended_buttons() {
        let b = base();
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        p.insert("K4".into(), 12);
        let out = encode(&b, &p).unwrap();
        assert_eq!(out[&8][4], 0x27);
        p.insert("K4".into(), 16);
        let out = encode(&b, &p).unwrap();
        assert_eq!(out[&8][4], 0x2b);
        p.insert("K4".into(), 26);
        let out = encode(&b, &p).unwrap();
        assert_eq!(out[&8][4], 0x2f);
        assert_eq!(&out[&200][0..6], &[0, 0, 0xff, 0xe9, 0, 0]);
        let mut back = defaults();
        decode(&out, &mut back).unwrap();
        assert_eq!(back["K4"], 26);
        // Vendor writer mapper (0x42e32e): DPI- (17) -> device 12, Fn (18) -> device 20.
        back.insert("K4".into(), 17);
        let out = encode(&b, &back).unwrap();
        assert_eq!(out[&8][4] & 31, 12);
        let mut back2 = defaults();
        decode(&out, &mut back2).unwrap();
        assert_eq!(back2["K4"], 17);
        back2.insert("K4".into(), 18);
        let out = encode(&b, &back2).unwrap();
        assert_eq!(out[&8][4] & 31, 20);
        let mut back3 = defaults();
        decode(&out, &mut back3).unwrap();
        assert_eq!(back3["K4"], 18);
    }
    #[test]
    fn replacing_action_preserves_next_slot() {
        let mut b = base();
        let next = [0, 0, 0xff, 0xcd, 0, 0, 4, 0, 0, 0];
        write_bytes(&mut b, entry_addr(4), &next).unwrap();
        b.get_mut(&8).unwrap()[4] = 0x2f;
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        p.insert("K5".into(), 4096 | 0x7b);
        let out = encode(&b, &p).unwrap();
        let mut shifted = next;
        shifted[5] = 8;
        assert_eq!(&read_entry(&out, 4).unwrap()[..10], &shifted);
        assert_eq!(out[&1024][3], 69);
        p.insert("K5".into(), 4);
        let restored = encode(&out, &p).unwrap();
        assert_eq!(&read_entry(&restored, 4).unwrap()[..10], &next);
    }
    #[test]
    fn mixed_media_matches_vendor_holdmode_and_volup_captures() {
        let b = base();
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        p.insert("K5".into(),26);
        p.insert("K4".into(),9);
        p.insert("MACRO4".into(),0);
        p.insert("K3".into(),30);
        let events = [[1,241,0,0,0,0,232,3],[1,240,0,0,0,0,232,3],[2,240,0,0,0,0,100,0]]
            .map(|dat| events::Event::read(&[],dat).unwrap());
        let specs = MacroMap::from([(4,(events.to_vec(),2,1))]);
        let mut prior = b.clone();
        prior.get_mut(&216).unwrap()[2] = 10;
        let out = encode_with_macros(&prior,&p,&specs).unwrap();
        for (addr, expected) in [
            (8,"2122232f2e2f0000"),(192,"ffe9000004000000"),(200,"0091ff0000000400"),
            (208,"0a000000ffe20028"),(216,"04000a0000000000"),(352,"ff00002804000a00"),
            (1024,"0100eff37f007f00"),(1032,"7f007f007f007f00"),(1040,"7f00eff17f007f00"),
            (1048,"7f007f007f007f00"),(1056,"7f0064f100000000"),(1064,"01009b047f001404"),
        ] { assert_eq!(out[&addr].hex(),expected,"block {addr}"); }
        p.insert("K3".into(),6);
        p.insert("K4".into(),0x1143);
        let mut prior = b;
        prior.get_mut(&192).unwrap()[6] = 128;
        let shortcut = encode(&prior,&p).unwrap();
        for (addr, expected) in [
            (8,"2122232f2e260000"),(192,"ffe9000004008000"),(200,"0082ffb700000400"),
            (208,"8000000000000000"),(352,"ff00000804000a00"),(1024,"010084e084060000"),
            (1032,"01009b047f001404"),
        ] { assert_eq!(shortcut[&addr].hex(),expected,"block {addr}"); }
    }
    #[test]
    fn button_response_vendor_captures() {
        let mut b = base();
        b.get_mut(&24).unwrap()[4] = 0x98;
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        assert_eq!(p["LED_TYPE"], 12);
        p.insert("LED_REACT_TYPE4".into(), 2);
        for (enabled, expected) in [(1, 0xa5), (0, 0x85)] {
            p.insert("LED_REACT_EN4".into(), enabled);
            let out = encode(&b, &p).unwrap();
            let mut capture = b.clone();
            capture.get_mut(&8).unwrap()[4] = expected;
            assert_eq!(out, capture);
            let mut back = defaults();
            decode(&out, &mut back).unwrap();
            assert_eq!(back["LED_REACT_EN4"], enabled);
            assert_eq!(back["LED_REACT_TYPE4"], 2);
            assert_eq!(back["K4"], 5);
        }
        p.insert("LED_REACT_TYPE4".into(), 4);
        assert!(encode(&b, &p).is_err());
    }
    #[test]
    fn button_response_slots_and_legacy_profiles() {
        let b = base();
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        for i in 0..6 {
            p.insert(format!("LED_REACT_TYPE{i}"), i % 4);
            p.insert(format!("LED_REACT_EN{i}"), i / 3);
        }
        p.insert("K4".into(), 4);
        let out = encode(&b, &p).unwrap();
        assert_eq!(out[&8], [1, 0x82, 0x43, 0x64, 0x24, 0xe6, 0, 0]);
        p.retain(|k, _| !k.starts_with("LED_REACT_"));
        assert_eq!(encode(&out, &p).unwrap(), out);
    }
    #[test]
    fn vendor_colors_match_mode3_capture_and_round_trip() {
        for rgb in 0..=255u8 {
            assert_eq!(display_channel(device_channel(rgb)), rgb | 15);
        }
        let mut b = base();
        b.get_mut(&24).unwrap()[4] = 0xb0;
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        let colors = [[255,239,15],[15,127,255],[255,15,127],[15,255,79],
                      [255,15,15],[15,255,255],[127,15,255]];
        for (i, rgb) in colors.into_iter().enumerate() {
            for (c,v) in ['R','G','B'].into_iter().zip(rgb) {
                let k = format!("LED_USER{i}_{c}");
                assert_eq!(display_channel(p[&k]), v);
                p.insert(k, device_channel(v));
            }
        }
        p.insert("DPI0_R".into(), device_channel(0));
        let out = encode(&b, &p).unwrap();
        assert_eq!(out[&32][0], 0x0f);
        assert_eq!(out[&32][1..], b[&32][1..]);
        for addr in [40,48,56] { assert_eq!(out[&addr], b[&addr]); }
    }
    #[test]
    fn simultaneous_shortcuts_replace_and_remove_by_slot() {
        let b = base();
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        p.insert("K5".into(), 0x1143);
        p.insert("K4".into(), 0x1156);
        p.insert("K3".into(), 0x137b);
        let first = encode(&b, &p).unwrap();
        assert_eq!(first[&1024].hex(), "010084e084060000");
        assert_eq!(first[&1032].hex(), "010084e084190000");
        assert_eq!(first[&1040].hex(), "010084e084e18445");
        let mut back = defaults();
        decode(&first, &mut back).unwrap();
        assert_eq!(back, p);
        back.insert("K4".into(), 0x1441);
        let second = encode(&first, &back).unwrap();
        assert_eq!(first[&1024], second[&1024]);
        assert_eq!(first[&1040], second[&1040]);
        assert_eq!(second[&1032].hex(), "010084e284040000");
        back.insert("K5".into(), 4);
        let third = encode(&second, &back).unwrap();
        assert_eq!(third[&1024], second[&1032]);
        assert_eq!(third[&1032], second[&1040]);
        assert_eq!(third[&1040], TERMINATOR);
        assert_eq!(third[&352][3], 16);
        decode(&third, &mut p).unwrap();
        assert_eq!(p, back);
    }
    #[test]
    fn advanced_macro_after_shortcut_matches_vendor_before_and_after_removal() {
        let b = base();
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        p.insert("K5".into(), 0x1143);
        p.insert("K4".into(), 9);
        p.insert("MACRO4".into(), 0);
        let mut r = library::MacroRec::blank("Mixed").record;
        let tables = &mut r[events::LED_BASE..];
        tables[..12].copy_from_slice(&[2,0,0,0,9,3,10,1,8,0,1,0]);
        tables[68..76].copy_from_slice(events::LED_PRESETS[2]);
        let steps = [
            [3,246,5,0,44,1,250,0], [9,248,5,0,0,0,128,0],
            [10,248,0,0,0,0,127,0], [14,249,0,0,0,0,50,0], [15,249,1,0,0,0,50,0],
        ].map(|dat| events::Event::read(&r,dat).unwrap());
        let specs = MacroMap::from([(4,(steps.to_vec(),0,1))]);
        let first = encode_with_macros(&b,&p,&specs).unwrap();
        // Original x86 event writer at 1032, following the captured Ctrl+C body.
        assert_eq!(first[&1024].hex(), "010084e084060000");
        let expected = [
            "01007bf6fbffd4fe","7f0081f805007f00","7ff8000032f92844","32f9388400000000",
            "0100000009030a01","0800010000000000","000000000b020100",
        ];
        for (i, bytes) in expected.iter().enumerate() {
            assert_eq!(first[&(1032 + i as u16 * 8)].hex(), *bytes);
        }
        assert_eq!(first[&1088], TERMINATOR);
        assert_eq!(read_entry(&first,4).unwrap()[1],7);
        p.insert("K5".into(),4);
        let moved = encode(&first,&p).unwrap();
        // Independent vendor output at 1024: only the two absolute addresses move.
        assert_eq!(moved[&1040].hex(),"7ff8000032f92044");
        assert_eq!(moved[&1048].hex(),"32f9308400000000");
        assert_eq!(moved[&1080], TERMINATOR);
        assert_eq!(moved, encode_with_macros(&b,&p,&specs).unwrap());
    }
    #[test]
    fn mixed_actions_move_led_tables_and_preserve_hold() {
        let b = base();
        let mut p = defaults();
        decode(&b,&mut p).unwrap();
        for i in [4,3] {
            p.insert(format!("K{i}"),9);
            p.insert(format!("MACRO{i}"),0);
        }
        p.insert("K5".into(),0x1143);
        let mut r = library::MacroRec::blank("Test").record;
        r[events::LED_BASE..events::LED_BASE+8].copy_from_slice(&[1,0,0,0,9,3,10,1]);
        let led = events::Event::read(&r,[14,249,0,0,0,0,50,0]).unwrap();
        let key = events::Event::read(&r,[1,65,0,0,0,0,10,0]).unwrap();
        let mut specs = MacroMap::from([(4,(vec![led],1,1)),(5,(vec![key],2,1))]);
        let first = encode_with_macros(&b,&p,&specs).unwrap();
        assert_eq!(first[&1032].hex(),"010032f910440000");
        assert_eq!(read_entry(&first,5).unwrap()[5],24);
        p.insert("K5".into(),4);
        let moved = encode(&first,&p).unwrap();
        assert_eq!(moved[&1024].hex(),"010032f908440000");
        assert_eq!(moved[&1032],first[&1040]);
        assert_eq!(moved[&1040],first[&1048]);
        assert_eq!(read_entry(&moved,5).unwrap()[5],16);
        assert_eq!(moved[&8][5],0x2e);
        specs.get_mut(&4).unwrap().0[0].dat[6..].copy_from_slice(&500u16.to_le_bytes());
        let resized = encode_with_macros(&moved,&p,&specs).unwrap();
        assert_eq!(resized[&1048],first[&1048]);
        assert_eq!(read_entry(&resized,5).unwrap()[5],24);
        p.insert("K4".into(),0x1156);
        let replaced = encode(&resized,&p).unwrap();
        assert_eq!(replaced[&1032],first[&1048]);
        assert_eq!(replaced[&1040],TERMINATOR);
        assert_eq!(read_entry(&replaced,5).unwrap()[5],8);
        assert_eq!(decode_shortcut(&replaced,4).unwrap(),0x1156);
    }
    #[test]
    fn shortcut_ctrl_c() {
        let b = base();
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        p.insert("K4".into(), 4096 | (1 << 8) | 0x43);
        let out = encode(&b, &p).unwrap();
        assert_eq!(out[&8][4], 0x2e);
        assert_eq!(&out[&200][0..4], &[0, 0x82, 0xff, 0xb7]);
        assert_eq!(out[&1024].hex(), "010084e084060000");
        assert_eq!(out[&1032].hex(), "01009b047f001404");
        assert_eq!((out[&110][0] as u16) | ((out[&110][1] as u16) << 8), 1040);
        assert_eq!(out[&352][3], 8);
        let mut back = defaults();
        decode(&out, &mut back).unwrap();
        assert_eq!(back["K4"], 4096 | (1 << 8) | 0x43);
        back.insert("K4".into(), 5);
        assert_eq!(encode(&out, &back).unwrap(), b);
    }
    #[test]
    fn extended_macro_edit_and_remove() {
        let b = base();
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        p.insert("K4".into(), 9);
        p.insert("MACRO4".into(), 0);
        let mut map = MacroMap::new();
        let mut r = library::MacroRec::blank("Test").record;
        r[events::LED_BASE..events::LED_BASE+8].copy_from_slice(&[1,0,0,0,9,3,10,1]);
        let led = events::Event::read(&r,[13,249,0,0,0,0,50,0]).unwrap();
        map.insert(4, (vec![led],0,1));
        let out = encode_with_macros(&b,&p,&map).unwrap();
        assert_eq!(out[&1024].hex(), "010032f908040000");
        assert_eq!(out[&1032].hex(), "0000000009030a01");
        assert_eq!(out[&352][3],16);
        map.get_mut(&4).unwrap().0[0].dat[0] = 15;
        let edited = encode_with_macros(&out,&p,&map).unwrap();
        assert_eq!(edited[&1024].hex(), "010032f908840000");
        p.insert("K4".into(),5);
        let restored = encode(&edited,&p).unwrap();
        assert_eq!(restored,b);
    }
    #[test]
    fn macro_copper() {
        let b = base();
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        p.insert("K4".into(), 9);
        p.insert("MACRO4".into(), 6);
        let events = [[1,241,0,0,0,0,232,3],[1,240,0,0,0,0,232,3],[2,240,0,0,0,0,100,0]]
            .map(|dat| events::Event::read(&[], dat).unwrap()).to_vec();
        let mut map = BTreeMap::new();
        map.insert(4usize, (events, 1u8, 10u8));
        let out = encode_with_macros(&b, &p, &map).unwrap();
        assert_eq!(out[&8][4], 0x2d);
        assert_eq!(&out[&200][0..8], &[0, 0x11, 0xff, 0, 0, 0, 0x84, 0]);
        assert_eq!(out[&208][0], 0x0a);
        assert_eq!(out[&352][3], 40);
        assert_eq!(out[&1024].hex(), "0100eff37f007f00");
        assert_eq!(out[&1056].hex(), "7f0064f100000000");
        assert_eq!(out[&1064].hex(), "01009b047f001404");
        let mut back = defaults();
        decode(&out, &mut back).unwrap();
        assert_eq!(back["K4"], 9);
        back.insert("K4".into(), 5);
        back.insert("MACRO4".into(), -1);
        assert_eq!(encode(&out, &back).unwrap(), b);
    }
    #[test]
    fn macro_modes() {
        let b = base();
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        p.insert("K4".into(), 9);
        p.insert("MACRO4".into(), 0);
        let events = [1,2].map(|t| events::Event::read(&[], [t,0x56,0,0,0,0,60,0]).unwrap()).to_vec();
        let mut map = BTreeMap::new();
        map.insert(4usize, (events.clone(), 0u8, 3u8));
        let out = encode_with_macros(&b, &p, &map).unwrap();
        assert_eq!(out[&8][4], 0x2d);
        assert_eq!(&read_entry(&out, 4).unwrap()[0..10], &[0, 2, 0xff, 0, 0, 0, 0x04, 0, 0x0a, 0]);
        assert_eq!(out[&1024].hex(), "0300bc193c190000");
        assert_eq!(out[&344][7], 0x03);
        let mut map = BTreeMap::new();
        map.insert(4usize, (events.clone(), 2u8, 1u8));
        let out = encode_with_macros(&b, &p, &map).unwrap();
        assert_eq!(out[&8][4], 0x2e);
        assert_eq!(&read_entry(&out, 4).unwrap()[0..10], &[0, 0x82, 0xff, 0, 0, 0, 0x04, 0, 0x0a, 0]);
        assert_eq!(out[&344][7], 0x03);
        let mut back = defaults();
        decode(&out, &mut back).unwrap();
        assert_eq!(back["K4"], 9);
        back.insert("K4".into(), 5);
        back.insert("MACRO4".into(), -1);
        assert_eq!(encode(&out, &back).unwrap(), b);
        let mut map = BTreeMap::new();
        map.insert(4usize, (events, 1u8, 1u8));
        let out = encode_with_macros(&b, &p, &map).unwrap();
        assert_eq!(out[&8][4], 0x2d);
        assert_eq!(&read_entry(&out, 4).unwrap()[0..10], &[0, 2, 0xff, 0, 0, 0, 0x84, 0, 0x0a, 0]);
    }
    #[test]
    fn flow_params() {
        let b = base();
        let mut p = defaults();
        decode(&b, &mut p).unwrap();
        p.insert("LED_TYPE".into(), 3);
        p.insert("LED_CYCTIME".into(), 3);
        p.insert("LED_BRIGHT".into(), 6);
        p.insert("LED_FEATURE_SYMMETRY".into(), 0);
        p.insert("LED_FEATURE_DIREC".into(), 1);
        p.insert("CYC_7COL_EN".into(), 126);
        let out = encode(&b, &p).unwrap();
        assert_eq!(out[&24].hex(), "193f1200b3fe0700");
        assert_eq!(out[&56].hex(), "0000140000008f60");
    }
    trait Hex {
        fn hex(&self) -> String;
    }
    impl Hex for [u8; 8] {
        fn hex(&self) -> String {
            self.iter().map(|b| format!("{b:02x}")).collect()
        }
    }
}
