use std::collections::HashMap;

pub struct Asm {
    pub org: u16,
    pub b: Vec<u8>,
    labels: HashMap<String, u16>,
    fix: Vec<(usize, String, u8)>,
    pub cycles: u32,
}

impl Asm {
    pub fn new(org: u16) -> Asm {
        Asm { org, b: vec![], labels: HashMap::new(), fix: vec![], cycles: 0 }
    }
    pub fn here(&self) -> u16 {
        self.org + self.b.len() as u16
    }
    pub fn label(&mut self, n: &str) {
        let h = self.here();
        assert!(self.labels.insert(n.into(), h).is_none(), "{n}");
    }
    pub fn raw(&mut self, v: &[u8]) {
        self.b.extend_from_slice(v);
    }
    pub fn imm(&mut self, op: u8, v: u8) {
        self.raw(&[op, v]);
        self.cycles += 2;
    }
    pub fn zp(&mut self, op: u8, v: u8) {
        self.raw(&[op, v]);
        self.cycles += if matches!(op, 0xE6 | 0xC6 | 0x06 | 0x46) { 5 } else { 3 };
    }
    pub fn abs(&mut self, op: u8, a: u16) {
        self.raw(&[op, a as u8, (a >> 8) as u8]);
        self.cycles += match op { 0x9D | 0x99 => 5, 0x4C => 3, 0x20 => 6, _ => 4 };
    }
    pub fn one(&mut self, op: u8) {
        self.raw(&[op]);
        self.cycles += match op { 0x68 => 4, 0x48 | 0x08 => 3, 0x60 | 0x40 => 6, _ => 2 };
    }
    pub fn br(&mut self, op: u8, l: &str) {
        self.fix.push((self.b.len() + 1, l.into(), 0));
        self.raw(&[op, 0]);
        self.cycles += 3;
    }
    pub fn jmp(&mut self, op: u8, l: &str) {
        self.fix.push((self.b.len() + 1, l.into(), 1));
        self.raw(&[op, 0, 0]);
        self.cycles += if op == 0x20 { 6 } else { 3 };
    }
    pub fn fix_far(&mut self, l: &str) {
        self.raw(&[0xF0, 3]);
        self.fix.push((self.b.len() + 1, l.into(), 1));
        self.raw(&[0x4C, 0, 0]);
        self.cycles += 5;
    }
    pub fn at(&self, l: &str) -> u16 {
        self.labels[l]
    }
    pub fn wait(&mut self, n: u32) {
        assert!(n >= 2 && n != 3 || n == 3, "wait {n}");
        let mut n = n;
        if n % 2 == 1 {
            self.zp(0x24, 0x00);
            n -= 3;
        }
        while n >= 2 {
            self.one(0xEA);
            n -= 2;
        }
    }
    pub fn done(mut self) -> Vec<u8> {
        for (p, l, k) in std::mem::take(&mut self.fix) {
            let t = *self.labels.get(&l).unwrap_or_else(|| panic!("no label {l}"));
            if k == 1 {
                self.b[p] = t as u8;
                self.b[p + 1] = (t >> 8) as u8;
            } else {
                let d = t as i32 - (self.org as i32 + p as i32 + 1);
                assert!((-128..128).contains(&d), "branch {l} {d}");
                self.b[p] = d as u8;
            }
        }
        self.b
    }
}
