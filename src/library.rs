use crate::{Profile, Store};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, path::Path};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct MacroRec {
    pub group: String,
    pub record: Vec<u8>,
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
pub enum Edit { Create, Rename, Delete, Reset, Add }

impl Library {
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("profiles-{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec(self)?)?;
        fs::rename(tmp, dir.join("profiles.json"))?;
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
        fs::remove_dir(dir).unwrap();
    }
}
