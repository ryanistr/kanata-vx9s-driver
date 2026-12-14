use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Blocks = [[u8; 8]; 3];
pub const ADDRESSES: [u8; 3] = [8, 16, 24];
pub const DPI: [u16; 17] = [200,400,600,800,1000,1200,1400,1600,1800,2000,2400,3200,4000,4800,5600,6400,7200];
const CODES: [u8; 17] = [1,2,3,4,5,6,7,8,9,10,12,13,14,15,16,17,18];
const SLOTS: [usize; 6] = [0,2,1,5,4,3];

// Flat keys preserve compatibility with the original standalone JSON files.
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
        ("DPI_SPEED".into(),6), ("WHEEL_SPEED".into(),6), ("FIRE_TIME".into(),500),
        ("DPI_LEVEL".into(),2), ("LED_TYPE".into(),6), ("LED_CYCTIME".into(),0)
    ]);
    for i in 0..6 {
        p.insert(format!("K{i}"),[1,3,2,6,5,4][i]);
        p.insert(format!("DPI_SET{i}"),[1,3,5,10,11,13][i]);
        p.insert(format!("DPI_SET_EN{i}"),1);
    }
    p
}

pub fn validate(p: &Profile) -> Result<()> {
    ensure!(p.keys().eq(defaults().keys()), "Invalid profile fields");
    for i in 0..6 {
        ensure!((1..=6).contains(&p[&format!("K{i}")]), "Unsupported button assignment");
        ensure!((0..17).contains(&p[&format!("DPI_SET{i}")]), "Invalid DPI");
        ensure!((0..=1).contains(&p[&format!("DPI_SET_EN{i}")]), "Invalid stage flag");
    }
    ensure!((0..6).any(|i| p[&format!("K{i}")]==1), "Keep a Left Click binding");
    ensure!((0..6).any(|i| p[&format!("DPI_SET_EN{i}")]==1), "Enable at least one stage");
    ensure!((0..6).contains(&p["DPI_LEVEL"]) && matches!(p["LED_TYPE"],6|13)
        && (0..5).contains(&p["LED_CYCTIME"]), "Invalid stage or LED mode");
    ensure!((1..=11).contains(&p["DPI_SPEED"]) && (1..=11).contains(&p["WHEEL_SPEED"])
        && (1..=5000).contains(&p["FIRE_TIME"]), "Invalid Windows settings");
    Ok(())
}

pub fn decode(raw: &Blocks, p: &mut Profile) -> Result<()> {
    for (i, &slot) in SLOTS.iter().enumerate() {
        p.insert(format!("K{i}"),raw[0][slot] as i32-32);
        let low = (raw[1][5+i/2] >> (4-4*(i%2))) & 15;
        let code = low | (((raw[1][3] >> i)&1)<<4);
        let level = CODES.iter().position(|v| *v==code).context("Unknown DPI code")?;
        p.insert(format!("DPI_SET{i}"),level as i32);
        p.insert(format!("DPI_SET_EN{i}"),((raw[2][1]>>i)&1) as i32);
    }
    match raw[2][4] {
        0xe0..=0xe4 => {
            p.insert("LED_TYPE".into(),6);
            p.insert("LED_CYCTIME".into(),(raw[2][4]&7) as i32);
        }
        0xe7 => {p.insert("LED_TYPE".into(),13);}
        _ => {} // preserve unrecognized lighting in encode()
    }
    validate(p)
}

pub fn encode(mut raw: Blocks, p: &Profile) -> Result<Blocks> {
    validate(p)?;
    for (i,&slot) in SLOTS.iter().enumerate() {
        ensure!((0x21..=0x26).contains(&raw[0][slot]),"Extended assignments are not supported");
        raw[0][slot]=32+p[&format!("K{i}")] as u8;
        let code=CODES[p[&format!("DPI_SET{i}")] as usize];
        let shift=4-4*(i%2);
        let n=5+i/2;
        raw[1][n]=(raw[1][n]&!(15<<shift))|((code&15)<<shift);
        raw[1][3]=(raw[1][3]&!(1<<i))|((code>>4)<<i);
        raw[2][1]=(raw[2][1]&!(1<<i))|((p[&format!("DPI_SET_EN{i}")] as u8)<<i);
    }
    if matches!(raw[2][4],0xe0..=0xe4|0xe7) {
        raw[2][4]=if p["LED_TYPE"]==13 {0xe7} else {0xe0+p["LED_CYCTIME"] as u8};
    }
    Ok(raw)
}

pub fn packet(op:u8,index:u8,address:u8,value:u8,last:u8)->[u8;8] {
    [7,0x18,op,index,address,0,value,last]
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE:Blocks=[[33,34,35,36,37,38,0,0],[0,0,0,0,8,0x24,0x6c,0xdf],[0x1a,0x3f,0x12,0,0xe0,0xff,7,0]];
    #[test]
    fn vendor_capture() {
        let mut p=defaults();
        decode(&BASE,&mut p).unwrap();
        assert_eq!(p,defaults());
        p.insert("K4".into(),4);
        p.insert("DPI_SET5".into(),12);
        p.insert("LED_CYCTIME".into(),2);
        let mut expected=BASE;
        expected[0][4]=0x24;
        expected[1][7]=0xde;
        expected[2][4]=0xe2;
        assert_eq!(encode(BASE,&p).unwrap(),expected);
        assert_eq!(encode(expected,&defaults()).unwrap(),BASE);
    }
    #[test]
    fn high_bits_and_reserved_fields() {
        let mut p=defaults();
        let mut raw=BASE;
        raw[1][3]=0xc0;
        raw[2][4]=0x99;
        for i in 0..6 {
            for d in 0..17 {
                p.insert(format!("DPI_SET{i}"),d);
                let b=encode(raw,&p).unwrap();
                assert_eq!(b[1][3]&0xc0,0xc0);
                assert_eq!(b[2][4],0x99);
                let mut back=defaults();
                decode(&b,&mut back).unwrap();
                assert_eq!(back,p);
            }
        }
    }
    #[test]
    fn no_left_click() {
        let mut p=defaults();
        p.insert("K0".into(),2);
        assert!(encode(BASE,&p).is_err());
    }
}
