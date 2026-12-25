use crate::nes::*;
use std::sync::Arc;

pub const SZ: usize = 0x800 + 0x800 + 0x2000 + 32 + 256 + 14;

pub fn load_state(rom: &Arc<Rom>, c: &[u8]) -> Nes {
    let mut n = Nes::new(rom.clone(), 0, 0, 1);
    n.ram.copy_from_slice(&c[..0x800]);
    n.ciram.copy_from_slice(&c[0x800..0x1000]);
    n.chr_ram.copy_from_slice(&c[0x1000..0x3000]);
    n.pal.copy_from_slice(&c[0x3000..0x3020]);
    n.oam.copy_from_slice(&c[0x3020..0x3120]);
    let r = &c[0x3120..SZ];
    n.a = r[0];
    n.x = r[1];
    n.y = r[2];
    n.s = r[3];
    n.p = r[4];
    n.pc = r[5] as u16 | (r[6] as u16) << 8;
    n.write(0x2000, r[7] & 0x7F);
    n.write(0x2001, r[8]);
    n.write(0xFFF0, 0x80);
    n.cycles += 1;
    n.m1_reg = [0x0E, 0, 0, 0];
    for i in 0..5 {
        n.write(0xFFF0, r[9] >> i);
        n.cycles += 1;
    }
    n.v = r[10] as u16 | (r[11] as u16) << 8;
    n.t = r[12] as u16 | (r[13] as u16) << 8;
    n.line = 240;
    n.dot = 0;
    n.resync_ppu();
    n.nmi_line = false;
    n.prev_nmi_line = false;
    n.need_nmi = false;
    n.write(0x2000, r[7]);
    n
}

pub fn save_state(n: &Nes) -> Vec<u8> {
    let mut o = Vec::with_capacity(SZ);
    o.extend_from_slice(&n.ram[..0x800]);
    o.extend_from_slice(&n.ciram[..0x800]);
    o.extend_from_slice(&n.chr_ram[..0x2000]);
    o.extend_from_slice(&n.pal[..32]);
    o.extend_from_slice(&n.oam[..256]);
    o.extend([n.a, n.x, n.y, n.s, n.p, n.pc as u8, (n.pc >> 8) as u8, n.ctrl, n.mask, n.m1_reg[3]]);
    o.extend([n.v as u8, (n.v >> 8) as u8, n.t as u8, (n.t >> 8) as u8]);
    o
}

pub struct R(pub u64);
impl R {
    pub fn new(seed: u64) -> R {
        let mut r = R(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
        for _ in 0..4 {
            r.n(2);
        }
        r
    }
    pub fn n(&mut self, k: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % k
    }
}
