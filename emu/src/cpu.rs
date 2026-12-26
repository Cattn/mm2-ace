use crate::nes::Nes;

const C: u8 = 1;
const Z: u8 = 2;
const I: u8 = 4;
const D: u8 = 8;
const B: u8 = 16;
const U: u8 = 32;
const V: u8 = 64;
const N: u8 = 128;

#[derive(Clone, Copy, PartialEq)]
enum K {
    R,
    W,
    M,
}

impl Nes {
    #[inline]
    fn nz(&mut self, v: u8) {
        self.p = (self.p & !(N | Z)) | (v & N) | if v == 0 { Z } else { 0 };
    }
    #[inline]
    fn setf(&mut self, f: u8, on: bool) {
        if on {
            self.p |= f
        } else {
            self.p &= !f
        }
    }
    #[inline]
    fn fetch(&mut self) -> u8 {
        let v = self.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }
    #[inline]
    fn fetch16(&mut self) -> u16 {
        let l = self.fetch() as u16;
        l | (self.fetch() as u16) << 8
    }
    #[inline]
    pub fn push(&mut self, v: u8) {
        self.write(0x100 | self.s as u16, v);
        self.s = self.s.wrapping_sub(1);
    }
    #[inline]
    fn pull(&mut self) -> u8 {
        self.s = self.s.wrapping_add(1);
        self.read(0x100 | self.s as u16)
    }

    fn interrupt(&mut self, brk: bool) {
        if brk {
            self.fetch();
        } else {
            self.read(self.pc);
            self.read(self.pc);
        }
        self.push((self.pc >> 8) as u8);
        self.push(self.pc as u8);
        let f = self.p | U | if brk { B } else { 0 } & B;
        let f = if brk { f } else { f & !B };
        let nmi = self.need_nmi;
        self.need_nmi = if nmi { false } else { self.need_nmi };
        self.push(f);
        self.p |= I;
        let vec = if nmi { 0xFFFA } else { 0xFFFE };
        let l = self.read(vec) as u16;
        let h = self.read(vec + 1) as u16;
        self.pc = l | h << 8;
        self.prev_need_nmi = false;
    }

    fn adc(&mut self, v: u8) {
        let r = self.a as u16 + v as u16 + (self.p & C) as u16;
        self.setf(C, r > 255);
        self.setf(V, (!(self.a ^ v) & (self.a ^ r as u8)) & 0x80 != 0);
        self.a = r as u8;
        self.nz(self.a);
    }
    fn cmp(&mut self, r: u8, v: u8) {
        self.setf(C, r >= v);
        self.nz(r.wrapping_sub(v));
    }

    fn ea_zpi(&mut self, i: u8) -> u16 {
        let b = self.fetch();
        self.read(b as u16);
        b.wrapping_add(i) as u16
    }
    fn ea_absi(&mut self, i: u8, k: K) -> u16 {
        let b = self.fetch16();
        let e = b.wrapping_add(i as u16);
        if k != K::R || (e ^ b) & 0xFF00 != 0 {
            self.read((b & 0xFF00) | (e & 0xFF));
        }
        e
    }
    fn ea_indx(&mut self) -> u16 {
        let b = self.fetch();
        self.read(b as u16);
        let p = b.wrapping_add(self.x);
        let l = self.read(p as u16) as u16;
        l | (self.read(p.wrapping_add(1) as u16) as u16) << 8
    }
    fn ea_indy(&mut self, k: K) -> u16 {
        let p = self.fetch();
        let l = self.read(p as u16) as u16;
        let b = l | (self.read(p.wrapping_add(1) as u16) as u16) << 8;
        let e = b.wrapping_add(self.y as u16);
        if k != K::R || (e ^ b) & 0xFF00 != 0 {
            self.read((b & 0xFF00) | (e & 0xFF));
        }
        e
    }

    fn sh(&mut self, base: u16, idx: u8, v: u8) {
        let e = base.wrapping_add(idx as u16);
        let cross = (e ^ base) & 0xFF00 != 0;
        self.read((base & 0xFF00) | (e & 0xFF));
        let r = v & ((base >> 8) as u8).wrapping_add(1);
        let addr = if cross { (r as u16) << 8 | (e & 0xFF) } else { e };
        self.write(addr, r);
    }

    fn branch(&mut self, t: bool) {
        let o = self.fetch() as i8;
        if t {
            if self.run_irq && !self.prev_run_irq {
                self.run_irq = false;
            }
            self.read(self.pc);
            let n = self.pc.wrapping_add(o as u16);
            if (n ^ self.pc) & 0xFF00 != 0 {
                self.read((self.pc & 0xFF00) | (n & 0xFF));
            }
            self.pc = n;
        }
    }

    fn rmw(&mut self, op: u8, v: u8) -> u8 {
        match op {
            0 => {
                self.setf(C, v & 0x80 != 0);
                v << 1
            }
            1 => {
                let c = self.p & C;
                self.setf(C, v & 0x80 != 0);
                v << 1 | c
            }
            2 => {
                self.setf(C, v & 1 != 0);
                v >> 1
            }
            3 => {
                let c = self.p & C;
                self.setf(C, v & 1 != 0);
                v >> 1 | c << 7
            }
            6 => v.wrapping_sub(1),
            _ => v.wrapping_add(1),
        }
    }

    fn alu(&mut self, op: u8, v: u8) {
        match op {
            0 => {
                self.a |= v;
                self.nz(self.a)
            }
            1 => {
                self.a &= v;
                self.nz(self.a)
            }
            2 => {
                self.a ^= v;
                self.nz(self.a)
            }
            3 => self.adc(v),
            5 => {
                self.a = v;
                self.nz(v)
            }
            6 => self.cmp(self.a, v),
            _ => self.adc(!v),
        }
    }

    pub fn step(&mut self) {
        if self.jammed {
            self.read(0xFFFF);
            return;
        }
        let c = self.cycles;
        let op = self.fetch();
        self.exec(op);
        let nmi = if self.nmi_fast && !(op & 0x1F == 0x10 && self.cycles == c + 3) { self.need_nmi } else { self.prev_need_nmi };
        if nmi || self.prev_run_irq {
            self.interrupt(false);
        }
    }

    fn exec(&mut self, op: u8) {
        let hi = op >> 5;
        match op {
            0x00 => self.interrupt(true),
            0x20 => {
                let l = self.fetch() as u16;
                self.read(if self.nmi_fast { self.pc } else { 0x100 | self.s as u16 });
                self.push((self.pc >> 8) as u8);
                self.push(self.pc as u8);
                let h = self.fetch() as u16;
                self.pc = l | h << 8;
            }
            0x40 => {
                self.read(self.pc);
                self.read(0x100 | self.s as u16);
                self.p = self.pull() & !B | U;
                let l = self.pull() as u16;
                let h = self.pull() as u16;
                self.pc = l | h << 8;
            }
            0x60 => {
                self.read(self.pc);
                self.read(0x100 | self.s as u16);
                let l = self.pull() as u16;
                let h = self.pull() as u16;
                self.pc = l | h << 8;
                self.read(self.pc);
                self.pc = self.pc.wrapping_add(1);
            }
            0x08 => {
                self.read(self.pc);
                self.push(self.p | B | U);
            }
            0x28 => {
                self.read(self.pc);
                self.read(0x100 | self.s as u16);
                self.p = self.pull() & !B | U;
            }
            0x48 => {
                self.read(self.pc);
                self.push(self.a);
            }
            0x68 => {
                self.read(self.pc);
                self.read(0x100 | self.s as u16);
                self.a = self.pull();
                self.nz(self.a);
            }
            0x4C => self.pc = self.fetch16(),
            0x6C => {
                let a = self.fetch16();
                let l = self.read(a) as u16;
                let h = self.read((a & 0xFF00) | (a.wrapping_add(1) & 0xFF)) as u16;
                self.pc = l | h << 8;
            }
            0x10 => self.branch(self.p & N == 0),
            0x30 => self.branch(self.p & N != 0),
            0x50 => self.branch(self.p & V == 0),
            0x70 => self.branch(self.p & V != 0),
            0x90 => self.branch(self.p & C == 0),
            0xB0 => self.branch(self.p & C != 0),
            0xD0 => self.branch(self.p & Z == 0),
            0xF0 => self.branch(self.p & Z != 0),
            0x18 | 0x38 | 0x58 | 0x78 | 0xB8 | 0xD8 | 0xF8 | 0x88 | 0xA8 | 0xC8 | 0xE8 | 0x8A | 0x9A
            | 0xAA | 0xBA | 0xCA | 0x98 | 0xEA | 0x1A | 0x3A | 0x5A | 0x7A | 0xDA | 0xFA => {
                self.read(self.pc);
                match op {
                    0x18 => self.p &= !C,
                    0x38 => self.p |= C,
                    0x58 => self.p &= !I,
                    0x78 => self.p |= I,
                    0xB8 => self.p &= !V,
                    0xD8 => self.p &= !D,
                    0xF8 => self.p |= D,
                    0x88 => {
                        self.y = self.y.wrapping_sub(1);
                        self.nz(self.y)
                    }
                    0xA8 => {
                        self.y = self.a;
                        self.nz(self.y)
                    }
                    0xC8 => {
                        self.y = self.y.wrapping_add(1);
                        self.nz(self.y)
                    }
                    0xE8 => {
                        self.x = self.x.wrapping_add(1);
                        self.nz(self.x)
                    }
                    0x8A => {
                        self.a = self.x;
                        self.nz(self.a)
                    }
                    0x9A => self.s = self.x,
                    0xAA => {
                        self.x = self.a;
                        self.nz(self.x)
                    }
                    0xBA => {
                        self.x = self.s;
                        self.nz(self.x)
                    }
                    0xCA => {
                        self.x = self.x.wrapping_sub(1);
                        self.nz(self.x)
                    }
                    0x98 => {
                        self.a = self.y;
                        self.nz(self.a)
                    }
                    _ => {}
                }
            }
            0x0A | 0x2A | 0x4A | 0x6A => {
                self.read(self.pc);
                self.a = self.rmw(hi, self.a);
                self.nz(self.a);
            }
            0x02 | 0x12 | 0x22 | 0x32 | 0x42 | 0x52 | 0x62 | 0x72 | 0x92 | 0xB2 | 0xD2 | 0xF2 => {
                self.jammed = true;
            }
            0x0B | 0x2B => {
                let v = self.fetch();
                self.a &= v;
                self.nz(self.a);
                self.setf(C, self.a & 0x80 != 0);
            }
            0x4B => {
                let v = self.fetch();
                self.a &= v;
                self.setf(C, self.a & 1 != 0);
                self.a >>= 1;
                self.nz(self.a);
            }
            0x6B => {
                let v = self.fetch();
                self.a = (self.a & v) >> 1 | (self.p & C) << 7;
                self.nz(self.a);
                self.setf(C, self.a & 0x40 != 0);
                self.setf(V, (self.a >> 6 ^ self.a >> 5) & 1 != 0);
            }
            0x8B => {
                let v = self.fetch();
                self.a = (self.a | 0xEE) & self.x & v;
                self.nz(self.a);
            }
            0xAB => {
                let v = self.fetch();
                self.a = v;
                self.x = v;
                self.nz(v);
            }
            0xCB => {
                let v = self.fetch();
                let t = self.a & self.x;
                self.cmp(t, v);
                self.x = t.wrapping_sub(v);
            }
            0xA0 | 0xA2 | 0xC0 | 0xE0 | 0x80 | 0x82 | 0x89 | 0xC2 | 0xE2 => {
                let v = self.fetch();
                match op {
                    0xA0 => {
                        self.y = v;
                        self.nz(v)
                    }
                    0xA2 => {
                        self.x = v;
                        self.nz(v)
                    }
                    0xC0 => self.cmp(self.y, v),
                    0xE0 => self.cmp(self.x, v),
                    _ => {}
                }
            }
            0xEB => {
                let v = self.fetch();
                self.adc(!v);
            }
            0x9C => {
                let b = self.fetch16();
                self.sh(b, self.x, self.y);
            }
            0x9E => {
                let b = self.fetch16();
                self.sh(b, self.y, self.x);
            }
            0x9F => {
                let b = self.fetch16();
                self.sh(b, self.y, self.a & self.x);
            }
            0x93 => {
                let p = self.fetch();
                let l = self.read(p as u16) as u16;
                let b = l | (self.read(p.wrapping_add(1) as u16) as u16) << 8;
                self.sh(b, self.y, self.a & self.x);
            }
            0x9B => {
                let b = self.fetch16();
                self.s = self.a & self.x;
                self.sh(b, self.y, self.s);
            }
            0xBB => {
                let e = self.ea_absi(self.y, K::R);
                let v = self.read(e) & self.s;
                self.a = v;
                self.x = v;
                self.s = v;
                self.nz(v);
            }
            _ => {
                let cc = op & 3;
                let mode = op >> 2 & 7;
                let store = hi == 4;
                let k = if store {
                    K::W
                } else if hi == 5 || cc == 1 || cc == 0 {
                    K::R
                } else {
                    K::M
                };
                let ix = if cc >= 2 && (hi == 4 || hi == 5) { self.y } else { self.x };
                if cc & 1 == 1 && mode == 2 {
                    let v = self.fetch();
                    self.alu(hi, v);
                    return;
                }
                let e = match mode {
                    0 => self.ea_indx(),
                    1 => self.fetch() as u16,
                    3 => self.fetch16(),
                    4 => self.ea_indy(k),
                    5 => self.ea_zpi(ix),
                    6 => self.ea_absi(self.y, k),
                    _ => self.ea_absi(ix, k),
                };
                match k {
                    K::W => {
                        let v = match cc {
                            0 => self.y,
                            1 => self.a,
                            2 => self.x,
                            _ => self.a & self.x,
                        };
                        self.write(e, v);
                    }
                    K::R => {
                        let v = self.read(e);
                        match cc {
                            0 => match hi {
                                1 if mode == 1 || mode == 3 => {
                                    self.p = (self.p & !(N | V | Z)) | (v & (N | V)) | if v & self.a == 0 { Z } else { 0 };
                                }
                                5 => {
                                    self.y = v;
                                    self.nz(v)
                                }
                                6 if mode == 1 || mode == 3 => self.cmp(self.y, v),
                                7 if mode == 1 || mode == 3 => self.cmp(self.x, v),
                                _ => {}
                            },
                            1 => self.alu(hi, v),
                            2 => {
                                self.x = v;
                                self.nz(v)
                            }
                            _ => {
                                self.a = v;
                                self.x = v;
                                self.nz(v)
                            }
                        }
                    }
                    K::M => {
                        let v = self.read(e);
                        self.write(e, v);
                        let r = self.rmw(hi, v);
                        self.write(e, r);
                        if cc == 2 {
                            self.nz(r);
                        } else {
                            self.alu(hi, r);
                        }
                    }
                }
            }
        }
    }
}
