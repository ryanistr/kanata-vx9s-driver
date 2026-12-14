use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// Device blocks (8 bytes each) at feature-report addresses.
pub const ADDRESSES: [u8; 7] = [8, 16, 24, 32, 40, 48, 56];
pub type Blocks = BTreeMap<u8, [u8; 8]>;
pub const DPI: [u16; 17] = [200, 400, 600, 800, 1000, 1200, 1400, 1600, 1800, 2000, 2400, 3200,
    4000, 4800, 5600, 6400, 7200];
const CODES: [u8; 17] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 13, 14, 15, 16, 17, 18];
const SLOTS: [usize; 6] = [0, 2, 1, 5, 4, 3];

pub type Profile = BTreeMap<String, i32>;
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
    ensure!(p.keys().eq(defaults().keys()), "Invalid profile fields");
    ensure!(in_range(p, "DPI_SPEED", 1, 11) && in_range(p, "WHEEL_SPEED", 1, 11), "Windows speed");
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
        ensure!(in_range(p, &format!("K{i}"), 1, 6), "Button assignment");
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
    ensure!((0..6).any(|i| p[&format!("K{i}")] == 1), "Keep a Left Click binding");
    ensure!((0..6).any(|i| p[&format!("DPI_SET_EN{i}")] == 1), "Enable at least one stage");
    Ok(())
}

fn block<'a>(raw: &'a Blocks, addr: u8) -> Result<&'a [u8; 8]> {
    raw.get(&addr).context("Missing device block")
}

pub fn decode(raw: &Blocks, p: &mut Profile) -> Result<()> {
    let b8 = block(raw, 8)?;
    let b16 = block(raw, 16)?;
    let b24 = block(raw, 24)?;
    for (i, &slot) in SLOTS.iter().enumerate() {
        p.insert(format!("K{i}"), b8[slot] as i32 - 0x20);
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
    if [32u8, 40, 48].iter().all(|a| raw.contains_key(a)) {
        for i in 0..6 {
            for (comp, name) in ['R', 'G', 'B'].iter().enumerate() {
                let k = i * 3 + comp;
                let byte = raw[&[32u8, 40, 48][k / 8]][k % 8];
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
    // `changes` is a full desired profile in this port; callers diff beforehand.
    let mut current = defaults();
    decode(raw, &mut current)?;
    let mut out: Blocks = raw.clone();
    validate(changes)?;
    for (i, &slot) in SLOTS.iter().enumerate() {
        ensure!((0x21..=0x26).contains(&out[&8][slot]), "Extended assignments are not supported");
        out.get_mut(&8).unwrap()[slot] = 0x20 + changes[&format!("K{i}")] as u8;
        let code = CODES[changes[&format!("DPI_SET{i}")] as usize];
        let shift = 4 - 4 * (i % 2);
        let n = 5 + i / 2;
        let b = out.get_mut(&16).unwrap();
        b[n] = (b[n] & !(15 << shift)) | ((code & 15) << shift);
        b[3] = (b[3] & !(1 << i)) | ((code >> 4) << i);
        let b = out.get_mut(&24).unwrap();
        b[1] = (b[1] & !(1 << i)) | ((changes[&format!("DPI_SET_EN{i}")] as u8) << i);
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
            let addr = [32u8, 40, 48][(k / 8) as usize];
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
    let left = (0..6).any(|i| out[&8][SLOTS[i]] == 0x21);
    let any_stage = out[&24][1] & 63 != 0;
    ensure!(left && any_stage, "Keep Left Click and a DPI stage");
    Ok(out)
}

pub fn packet(op: u8, index: u8, address: u8, value: u8, last: u8) -> [u8; 8] {
    [7, 0x18, op, index, address, 0, value, last]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base() -> Blocks {
        Blocks::from([
            (8, [33, 34, 35, 36, 37, 38, 0, 0]),
            (16, [0, 0, 0, 0, 8, 0x24, 0x6c, 0xdf]),
            (24, [0x19, 0x3f, 0x12, 0, 0xe0, 0xff, 7, 0]),
            (32, [0x00, 0x1f, 0xff, 0xff, 0x80, 0x0f, 0x0f, 0xff]),
            (40, [0x80, 0xf0, 0x00, 0xbf, 0x00, 0xff, 0xf0, 0xf0]),
            (48, [0x00, 0x00, 0xff, 0x3f, 0, 0, 0, 0]),
            (56, [0, 0, 0x44, 0, 0, 0, 0x8f, 0]),
        ])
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
