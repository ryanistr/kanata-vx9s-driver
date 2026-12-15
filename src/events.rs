use anyhow::{ensure, Context, Result};

pub const LED_BASE: usize = 81 + 275 * 8;
pub fn delay(ms: u16) -> [u8; 8] {
    let [lo, hi] = ms.to_le_bytes();
    [0, 0, 0, 0, 0, 0, lo, hi]
}
pub const DPI_VALUES: [u16; 15] = [200,400,600,800,1000,1200,1600,1600,2000,2000,2400,2400,3200,4000,4800];

#[derive(Clone, Debug)]
pub struct Event {
    pub dat: [u8; 8],
    pub led: Vec<u8>,
}

impl Event {
    pub fn read(record: &[u8], dat: [u8; 8]) -> Result<Self> {
        let mut led = Vec::new();
        if dat[1] == 0xf9 {
            let start = LED_BASE + usize::from(dat[2]) * 68;
            let params = record.get(start..start + 68).context("Invalid LED index")?;
            ensure!((1..=16).contains(&params[0]), "Invalid LED step count");
            led.extend_from_slice(&params[..4 + params[0] as usize * 4]);
        }
        Ok(Self { dat, led })
    }
}

pub fn xy(x: i16, y: i16) -> [u8; 8] {
    let mut e = [3 + 2 * u8::from(x >= 0) + u8::from(y >= 0), 0xf6, 0, 0, 0, 0, 0, 0];
    e[2..4].copy_from_slice(&x.unsigned_abs().to_le_bytes());
    e[4..6].copy_from_slice(&y.unsigned_abs().to_le_bytes());
    e
}

pub fn coordinates(e: &[u8; 8]) -> (i16, i16) {
    let x = i16::from_le_bytes([e[2], e[3]]);
    let y = i16::from_le_bytes([e[4], e[5]]);
    (if e[0] < 5 { x.wrapping_neg() } else { x },
     if e[0] & 1 == 1 { y.wrapping_neg() } else { y })
}

pub fn update_counts(record: &mut [u8], events: &[[u8; 8]]) {
    for (offset, code) in [(65, 0xf6), (69, 0xf8), (73, 0xf9)] {
        record[offset] = events.iter().filter(|e| e[1] == code).count() as u8;
        if offset != 73 { record[offset + 1] = 0; }
    }
}

// The vendor counts instructions and delay ticks, not inline arguments or LED tables.
pub fn compile(events: &[Event], count: u8, address: usize) -> Result<(Vec<u8>, usize)> {
    let mut body = vec![count.max(1), 0];
    let mut tables = Vec::new();
    let mut instructions = 0;
    for event in events {
        let e = event.dat;
        let delay = u16::from_le_bytes([e[6], e[7]]).clamp(1, 10000);
        let ticks = (delay - 1) / 127;
        let time = (delay - 127 * ticks) as u8;
        instructions += 1 + ticks as usize;
        ensure!(instructions <= 127, "Too many macro instructions");
        match (e[0], e[1]) {
            // Vendor 0x434e15: a zero device code waits regardless of the action byte.
            (_, 0) => body.extend([time, 0]),
            (3..=6, 0xf6) => {
                let (x, y) = coordinates(&e);
                body.extend([time, 0xf6]);
                body.extend(x.to_le_bytes());
                body.extend(y.to_le_bytes());
            }
            (9 | 10, 0xf8) => {
                ensure!(e[0] == 10 || (1..=15).contains(&e[2]), "Invalid macro DPI");
                body.extend([time | if e[0] == 9 { 128 } else { 0 }, 0xf8, e[2], 0]);
            }
            (13..=15, 0xf9) => {
                ensure!(tables.len() < 5 && !event.led.is_empty() && (1..=16).contains(&event.led[0])
                    && event.led.len() == 4 + 4 * event.led[0] as usize, "Invalid macro LED parameters");
                body.extend([time, 0xf9]);
                tables.push((body.len(), e[0] - 13, &event.led));
                body.extend([0, 0]);
            }
            (1 | 2, code) => {
                let device = match code {
                    240 => 241, 241 => 243, 242 => 242,
                    _ => crate::vk_to_hid(code.into()).context("Unsupported macro key code")?,
                };
                body.extend([time | if e[0] == 1 { 128 } else { 0 }, device]);
            }
            _ => anyhow::bail!("Unsupported DAT event {}/{}", e[0], e[1]),
        }
        for _ in 0..ticks { body.extend([127, 0]); }
    }
    body.resize(body.len().next_multiple_of(8), 0);
    for (pos, mode, params) in tables {
        let ptr = address + body.len();
        ensure!(ptr < 0x4000, "LED address out of range");
        body[pos] = ptr as u8;
        body[pos + 1] = (ptr >> 8) as u8 | (mode << 6);
        body.push(params[0] - 1);
        body.extend_from_slice(&params[1..]);
        body.resize(body.len().next_multiple_of(8), 0);
    }
    Ok((body, instructions))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::MacroRec;
    #[test]
    fn standalone_delay_matches_vendor_writer() {
        let steps = [[1,65,0,0,0,0,10,0], delay(250), [2,65,0,0,0,0,10,0]]
            .map(|e| Event::read(&[], e).unwrap());
        let (bytes, count) = compile(&steps, 1, 1024).unwrap();
        assert_eq!(bytes, [1,0,138,4,123,0,127,0,10,4,0,0,0,0,0,0]);
        assert_eq!(count, 4);
        for ms in [1,127,128,254,255,10000] {
            let (bytes, count) = compile(&[Event::read(&[],delay(ms)).unwrap()],1,1024).unwrap();
            let waits = &bytes[2..2+count*2];
            assert!(waits.chunks_exact(2).all(|p| p[1] == 0 && (1..=127).contains(&p[0])));
            assert_eq!(waits.iter().map(|&v| v as u16).sum::<u16>(), ms);
        }
    }
    #[test]
    fn vendor_dat_xy_and_mouse_capture() {
        // Installed DAT record 0; F0 -> F1 verified in MouseDownUp HID capture.
        let r = MacroRec::blank("Test");
        let events = [[1,240,0,0,0,0,4,0], [4,246,0,0,2,0,4,0], [2,240,0,0,0,0,1,0]]
            .map(|e| Event::read(&r.record, e).unwrap());
        let (bytes, n) = compile(&events, 1, 1024).unwrap();
        assert_eq!(bytes, [1,0,132,241,4,246,0,0,2,0,1,241,0,0,0,0]);
        assert_eq!(n, 3);
    }
    #[test]
    fn vendor_emulated_xy_dpi_led() {
        // x86 event writer 0x43439f..0x434f63, separate from physical USB captures.
        let mut r = MacroRec::blank("Test").record;
        r[LED_BASE..LED_BASE+8].copy_from_slice(&[1,0,0,0,9,3,10,1]);
        let events = [[4,246,0,0,2,0,4,0], [9,248,5,0,0,0,50,0], [14,249,0,0,0,0,50,0]]
            .map(|e| Event::read(&r, e).unwrap());
        let (bytes, n) = compile(&events, 1, 1024).unwrap();
        assert_eq!(bytes, [1,0,4,246,0,0,2,0,178,248,5,0,50,249,16,68,0,0,0,0,9,3,10,1]);
        assert_eq!(n, 3);
        let mut e = xy(-5,-300);
        e[6] = 50;
        assert_eq!(compile(&[Event::read(&r,e).unwrap()],1,1024).unwrap().0,
            [1,0,50,246,251,255,212,254]);
        assert!(Event::read(&r,[13,249,5,0,0,0,0,0]).is_err());
    }
}
