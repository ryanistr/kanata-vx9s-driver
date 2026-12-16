use crate::{Profile, Store};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, path::Path};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct MacroRec {
    pub group: String,
    pub record: Vec<u8>,
}

pub fn macro_name(record: &[u8]) -> String {
    let units: Vec<_> = record[..60].chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
    if units.is_empty() { "Macro".into() } else { String::from_utf16_lossy(&units) }
}

pub fn shortcut_name(vk: u8) -> String {
    match vk {
        0x70..=0x7b => format!("F{}", vk - 0x70 + 1),
        13 => "Enter".into(), 27 => "Esc".into(), 8 => "Backspace".into(),
        9 => "Tab".into(), 32 => "Space".into(),
        37 => "Left".into(), 38 => "Up".into(), 39 => "Right".into(), 40 => "Down".into(),
        16 => "Shift".into(), 17 => "Ctrl".into(), 18 => "Alt".into(), 91 => "Win".into(),
        240 => "Left mouse button".into(), 241 => "Right mouse button".into(),
        242 => "Middle mouse button".into(),
        _ if vk.is_ascii_digit() || vk.is_ascii_uppercase() => (vk as char).to_string(),
        _ => format!("VK {vk}"),
    }
}

pub fn readable_group(group: &str, macros: &[MacroRec]) -> String {
    use crate::events::{coordinates, Event, DPI_VALUES};
    let rows: Vec<_> = macros.iter().filter(|m| m.group == group).collect();
    let mut lines = vec![format!("group = {group}"), format!("macro_count = {}", rows.len())];
    for (i, m) in rows.into_iter().enumerate() {
        let r = &m.record;
        let playback = match r[60] {
            0 if r[61] <= 1 => "Play once".into(),
            0 => format!("Repeat {} times", r[61]),
            1 => "Toggle until pressed again".into(),
            2 => "Repeat while held".into(),
            mode => format!("Unknown mode {mode}"),
        };
        lines.extend([String::new(), format!("[macro_{}]", i + 1),
            format!("name = {}", macro_name(r).replace(['\r', '\n'], " ")),
            format!("playback = {playback}"), format!("step_count = {}", r[63])]);
        for (j, row) in r[81..].chunks_exact(8).take(r[63] as usize).enumerate() {
            let e: [u8; 8] = row.try_into().unwrap();
            if e[1] == 0 {
                lines.push(format!("key_{} = Wait {} ms", j + 1, u16::from_le_bytes([e[6], e[7]])));
                continue;
            }
            let action = match (e[0], e[1]) {
                (1, k) => format!("Press {}", shortcut_name(k)),
                (2, k) => format!("Release {}", shortcut_name(k)),
                (3..=6, 246) => {
                    let (x,y) = coordinates(&e);
                    format!("Move mouse X={x:+}, Y={y:+}")
                }
                (9, 248) => DPI_VALUES.get(e[2].wrapping_sub(1) as usize)
                    .map(|v| format!("Set DPI to {v}")).unwrap_or_else(|| format!("DPI code {}",e[2])),
                (10, 248) => "Restore previous DPI".into(),
                (13..=15, 249) => match Event::read(r,e) {
                    Ok(ev) => {
                        let program = crate::events::LedProgram::parse(&ev.led).expect("validated LED event");
                        let steps = program.steps.iter().enumerate()
                            .map(|(n,s)| format!("step {}: {}", n+1,s.description()))
                            .collect::<Vec<_>>().join("; ");
                        format!("LED mode {} ({steps})", e[0]-12)
                    }
                    Err(_) => "Invalid LED parameters".into(),
                },
                (t,k) => format!("Unknown event type {t}, code {k}"),
            };
            lines.push(format!("key_{} = {action} | delay = {} ms", j + 1, u16::from_le_bytes([e[6],e[7]])));
        }
    }
    lines.push(String::new());
    lines.join("\r\n")
}

impl MacroRec {
    pub fn blank(group: &str) -> Self {
        let mut record = vec![0; 2621];
        record[..6].copy_from_slice(b"N\0e\0w\0");
        record[61] = 1;
        record[76] = 10;
        Self { group: group.into(), record }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Library {
    #[serde(flatten)]
    pub store: Store,
    #[serde(default)]
    pub macros: Vec<MacroRec>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Edit { Create, Rename, RenameMacro, Delete, Reset, Add }

impl Library {
    pub fn check_backup(&self) -> Result<()> {
        ensure!(self.store.active < self.store.profiles.len(), "Invalid active profile");
        ensure!(self.macros.len() <= 256, "Too many macros");
        for m in &self.macros {
            ensure!(m.record.len() == 2621, "Invalid macro record");
            ensure!(!m.group.trim().is_empty() && !m.group.chars().any(|c| c.is_control()
                || r#"\/:*?"<>|"#.contains(c)), "Invalid macro group");
        }
        for p in &self.store.profiles {
            crate::validate(p)?;
            for i in 0..6 {
                if p[&format!("K{i}")] == 9 {
                    ensure!((p[&format!("MACRO{i}")] as usize) < self.macros.len(),
                        "Button {} references a missing macro", i+1);
                }
            }
        }
        Ok(())
    }

    pub fn read_backup(bytes: &[u8]) -> Result<Self> {
        let backup: Self = serde_json::from_slice(bytes).context("Invalid Kanata backup")?;
        backup.check_backup()?;
        Ok(backup)
    }

    pub fn write_backup(&self, path: &Path) -> Result<()> {
        self.check_backup()?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec(self)?)?;
        fs::rename(tmp, path)?;
        Ok(())
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        self.save_inner(dir, true)
    }

    /// Keep the checkpoint from the first keystroke for the entire recording.
    pub fn continue_recording(&self, dir: &Path) -> Result<()> {
        self.save_inner(dir, false)
    }

    fn save_inner(&self, dir: &Path, rotate: bool) -> Result<()> {
        fs::create_dir_all(dir)?;
        let path = dir.join("profiles.json");
        let previous = dir.join("previous.json");
        let bytes = serde_json::to_vec(self)?;
        // Never rotate an unreadable save over a usable recovery copy.
        match fs::read(&path) {
            Ok(old) if old == bytes => return Ok(()),
            Ok(old) if rotate => {
                if let Ok(valid) = Self::read_backup(&old) {
                    valid.write_backup(&previous)?;
                }
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if !previous.exists() && self.check_backup().is_ok() {
                    self.write_backup(&previous)?;
                }
            }
            Err(e) => return Err(e.into()),
        }
        let tmp = dir.join(format!("profiles-{}.tmp", std::process::id()));
        fs::write(&tmp, bytes)?;
        fs::rename(tmp, path)?;
        Ok(())
    }

    fn check_name(&self, name: &str, except: Option<&str>) -> Result<()> {
        ensure!(!name.is_empty() && name.encode_utf16().count() <= 29
            && !name.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
            && !name.ends_with('.'), "Enter a valid group name (1–29 characters)");
        ensure!(!self.macros.iter().any(|m| Some(m.group.as_str()) != except
            && m.group.to_lowercase() == name.to_lowercase()), "Group name already in use");
        Ok(())
    }

    pub fn append_group(&mut self, name: &str, records: Vec<Vec<u8>>) -> Result<usize> {
        let name = name.trim();
        self.check_name(name, None)?;
        ensure!(self.macros.iter().map(|m| &m.group).collect::<BTreeSet<_>>().len() < 12,
            "Maximum 12 macro groups");
        ensure!(!records.is_empty() && records.iter().all(|r| r.len() == 2621), "Invalid macro group");
        let first = self.macros.len();
        ensure!(first + records.len() <= 256, "Maximum 256 macros");
        self.macros.extend(records.into_iter().map(|record| MacroRec { group: name.into(), record }));
        Ok(first)
    }

    pub fn edit(&mut self, draft: &mut Profile, selected: usize, op: Edit, name: &str) -> Result<usize> {
        let group = self.macros.get(selected).context("Select a macro")?.group.clone();
        let name = name.trim();
        match op {
            Edit::RenameMacro => {
                ensure!(!name.is_empty() && !name.chars().any(char::is_control)
                    && name.encode_utf16().count() <= 29, "Enter a macro name (1–29 UTF-16 units)");
                ensure!(!self.macros.iter().enumerate().any(|(i,m)| i != selected && m.group == group
                    && macro_name(&m.record).to_lowercase() == name.to_lowercase()), "Macro name already in use");
                let field = &mut self.macros[selected].record[..60];
                field.fill(0);
                for (dst, unit) in field.chunks_exact_mut(2).zip(name.encode_utf16()) {
                    dst.copy_from_slice(&unit.to_le_bytes());
                }
                return Ok(selected);
            }
            Edit::Create => return self.append_group(name, vec![MacroRec::blank(name).record]),
            Edit::Add => {
                ensure!(self.macros.len() < 256, "Maximum 256 macros");
                self.macros.push(MacroRec::blank(&group));
                return Ok(self.macros.len() - 1);
            }
            Edit::Rename => {
                self.check_name(name, Some(&group))?;
                for m in &mut self.macros {
                    if m.group == group { m.group = name.into(); }
                }
                return Ok(selected);
            }
            Edit::Delete | Edit::Reset => {}
        }
        // Preserve referenced records by identity, even for identical names and contents.
        let mut used = BTreeSet::new();
        for p in self.store.profiles.iter().chain(std::iter::once(&*draft)) {
            for i in 0..6 {
                if p[&format!("K{i}")] == 9 {
                    let idx = p[&format!("MACRO{i}")] as usize;
                    ensure!(idx < self.macros.len(), "Missing assigned macro; reassign it first");
                    used.insert(idx);
                }
            }
        }
        let mut recovery = "Recovered".to_string();
        while self.macros.iter().any(|m| m.group.eq_ignore_ascii_case(&recovery)) {
            recovery.push('+');
        }
        let mut map = vec![-1; self.macros.len()];
        let mut kept = Vec::new();
        for (idx, mut m) in self.macros.drain(..).enumerate() {
            if op == Edit::Reset || m.group == group {
                if !used.contains(&idx) { continue; }
                m.group = recovery.clone();
            }
            map[idx] = kept.len() as i32;
            kept.push(m);
        }
        for p in self.store.profiles.iter_mut().chain(std::iter::once(draft)) {
            for i in 0..6 {
                let k = format!("MACRO{i}");
                let idx = p[&k] as usize;
                p.insert(k, map.get(idx).copied().unwrap_or(-1));
            }
        }
        if kept.is_empty() || (op == Edit::Reset && kept.len() < 256) {
            kept.push(MacroRec::blank("Custom"));
        }
        self.macros = kept;
        Ok(if op == Edit::Reset { self.macros.len() - 1 } else { selected.min(self.macros.len() - 1) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_preserves_bindings_and_survives_corrupt_primary() {
        let dir = std::env::temp_dir().join(format!("kanata-backup-{}", std::process::id()));
        let mut lib = Library { store: Store::default(), macros: vec![MacroRec::blank("Test")] };
        lib.store.active = 3;
        lib.store.profiles[3].insert("K4".into(),9);
        lib.store.profiles[3].insert("MACRO4".into(),0);
        lib.save(&dir).unwrap();
        lib.macros[0].record[61] = 5;
        lib.save(&dir).unwrap();
        lib.macros[0].record[61] = 8;
        lib.continue_recording(&dir).unwrap();
        lib.save(&dir).unwrap();
        fs::write(dir.join("profiles.json"), b"{").unwrap();
        lib.save(&dir).unwrap();
        let mut old = Library::read_backup(&fs::read(dir.join("previous.json")).unwrap()).unwrap();
        assert_eq!(old.store.active,3);
        assert_eq!(old.store.profiles,lib.store.profiles);
        assert_eq!(old.macros[0].record[61],1);
        old.macros.clear();
        assert!(Library::read_backup(&serde_json::to_vec(&old).unwrap()).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn rename_and_delay_survive_reload_without_rebinding() {
        let mut m = MacroRec::blank("Office");
        m.record[63] = 1;
        m.record[81..89].copy_from_slice(&crate::events::delay(250));
        m.record[crate::events::LED_BASE] = 1;
        let mut lib = Library { store: Store::default(), macros: vec![MacroRec::blank("Office"),m.clone()] };
        let mut draft = crate::defaults();
        draft.insert("K4".into(),9);
        draft.insert("MACRO4".into(),1);
        lib.store.profiles[2] = draft.clone();
        for bad in [" ", "new", "1234567890123456789012345678😀"] {
            assert!(lib.edit(&mut draft,1,Edit::RenameMacro,bad).is_err());
        }
        assert_eq!(lib.edit(&mut draft,1,Edit::RenameMacro,"Pause ⏱").unwrap(),1);
        let saved: Library = serde_json::from_slice(&serde_json::to_vec(&lib).unwrap()).unwrap();
        assert_eq!(saved.store.profiles[2], draft);
        assert_eq!(draft["MACRO4"],1);
        assert_eq!(macro_name(&saved.macros[0].record),"New");
        assert_eq!(macro_name(&saved.macros[1].record),"Pause ⏱");
        assert_eq!(saved.macros[1].record[60..],m.record[60..]);
        assert!(readable_group("Office",&saved.macros).contains("key_1 = Wait 250 ms"));
    }
    #[test]
    fn readable_export_keeps_group_order_and_numbers_steps() {
        let mut a = MacroRec::blank("Office");
        a.record[61] = 3;
        a.record[63] = 3;
        a.record[81..105].copy_from_slice(&[1,0x39,0,0,0,0,44,1, 2,0x39,0,0,0,0,10,0, 4,246,5,0,2,0,20,0]);
        let mut b = MacroRec::blank("Office");
        b.record[60] = 2;
        b.record[63] = 1;
        b.record[81..89].copy_from_slice(&[9,248,5,0,0,0,50,0]);
        let text = readable_group("Office", &[a, MacroRec::blank("Other"), b]);
        assert!(text.starts_with("group = Office\r\nmacro_count = 2\r\n\r\n[macro_1]"));
        assert!(text.contains("playback = Repeat 3 times"));
        assert!(text.contains("key_1 = Press 9 | delay = 300 ms\r\nkey_2 = Release 9"));
        assert!(text.contains("key_3 = Move mouse X=-5, Y=+2"));
        assert!(text.contains("[macro_2]\r\nname = New\r\nplayback = Repeat while held\r\nstep_count = 1\r\nkey_1 = Set DPI to 1000"));
    }
    #[test]
    fn groups_survive_restart_and_keep_saved_and_pending_assignments() {
        let store = Store::default();
        let mut lib: Library = serde_json::from_slice(&serde_json::to_vec(&store).unwrap()).unwrap();
        lib.macros.push(MacroRec::blank("Z"));
        let mut draft = crate::defaults();
        let a = lib.edit(&mut draft, 0, Edit::Create, "A").unwrap();
        let b = lib.edit(&mut draft, a, Edit::Add, "").unwrap();
        lib.macros[a].record[61] = 5;
        lib.macros[b].record[61] = 8;
        lib.edit(&mut draft, a, Edit::Rename, "First").unwrap();
        assert_eq!(lib.macros[b].group, "First");
        assert!(lib.edit(&mut draft, a, Edit::Rename, "z").is_err());
        for p in lib.store.profiles.iter_mut().chain(std::iter::once(&mut draft)) {
            p.insert("K4".into(), 9);
            p.insert("MACRO4".into(), a as i32);
        }
        draft.insert("MACRO4".into(), b as i32);
        let dir = std::env::temp_dir().join(format!("vx9s-test-{}", std::process::id()));
        for (idx, op) in [(0, Edit::Delete), (0, Edit::Delete), (0, Edit::Reset)] {
            lib.edit(&mut draft, idx, op, "").unwrap();
            lib.save(&dir).unwrap();
            lib = serde_json::from_slice(&fs::read(dir.join("profiles.json")).unwrap()).unwrap();
            for p in &lib.store.profiles {
                assert_eq!(lib.macros[p["MACRO4"] as usize].record[61], 5);
            }
            assert_eq!(lib.macros[draft["MACRO4"] as usize].record[61], 8);
        }
        assert_eq!(lib.macros.last().unwrap().group, "Custom");
        fs::remove_file(dir.join("profiles.json")).unwrap();
        fs::remove_file(dir.join("previous.json")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
