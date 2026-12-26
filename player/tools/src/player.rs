use crate::asm::Asm;

pub const TILES: usize = 41;
pub const RECS: usize = TILES + 1;
pub const FIRST: usize = 8;
pub const TOP: usize = 23;
pub const BUF: u16 = 0x0600;
pub const PAGE_A: usize = 25;
pub const FLIP: u8 = 0xC0;

pub fn to_pad(b: u8) -> u8 {
    (b ^ FLIP).reverse_bits()
}

pub fn address(tile: usize) -> u16 {
    let r = tile / 32;
    let plane = (r / 8) & 1;
    let table = r / 16;
    (table * 0x1000 + (tile & 255) * 16 + plane * 8) as u16
}

pub fn stage1(org: u16, entry: u16) -> Vec<u8> {
    let mut a = Asm::new(org);
    a.imm(0xA9, 0x10);
    a.abs(0x8D, 0x2008);
    a.imm(0xA9, 0x06);
    a.abs(0x8D, 0x2009);
    a.imm(0xA2, 0x01);
    a.one(0xCA);
    a.zp(0x86, 0x10);
    a.imm(0xA9, 0x02);
    a.zp(0x85, 0x11);
    a.label("l");
    a.abs(0x20, 0xD0D4);
    a.imm(0xA0, 0x01);
    a.one(0x88);
    a.zp(0xA5, 0x23);
    a.zp(0x91, 0x10);
    a.one(0xC8);
    a.zp(0xA5, 0x24);
    a.zp(0x91, 0x10);
    a.zp(0xE6, 0x10);
    a.zp(0xE6, 0x10);
    a.br(0xD0, "l");
    a.zp(0xE6, 0x11);
    a.zp(0xA5, 0x11);
    a.imm(0xC9, 0x08);
    a.br(0xD0, "l");
    a.abs(0x4C, entry);
    a.done()
}

fn read_record(a: &mut Asm) {
    for p in 0..5u16 {
        a.imm(0xA9, 1);
        a.abs(0x8D, 0x4016);
        a.one(0x4A);
        a.abs(0x8D, 0x4016);
        for q in 0..2u16 {
            a.abs(0xAD, 0x4016 + q);
            for _ in 0..7 {
                a.one(0x0A);
                a.abs(0x4D, 0x4016 + q);
            }
            a.label(&format!("st{}", p * 2 + q));
            a.abs(0x99, BUF + p * 2 + q);
        }
    }
}

fn upload(a: &mut Asm, name: &str, base: u16, limit: u8) {
    a.label(name);
    for i in 0..10u16 {
        a.abs(0xBD, base + i);
        a.abs(0x8D, if i < 2 { 0x2006 } else { 0x2007 });
    }
    a.one(0x8A);
    a.one(0x18);
    a.imm(0x69, 10);
    a.one(0xAA);
    if limit == 0 {
        a.zp(0xE4, 0x14);
    } else {
        a.imm(0xE0, limit);
    }
    a.br(0xD0, name);
}

pub struct Timing {
    pub on: u32,
    pub split: u32,
    pub off: u32,
}

pub fn player(t: &Timing) -> (Vec<u8>, u16, u16) {
    let mut a = Asm::new(0x0200);
    a.label("go");
    a.jmp(0x20, "clear");
    a.abs(0xAD, 0x2002);
    a.label("v2");
    a.abs(0x2C, 0x2002);
    a.br(0x10, "v2");
    a.imm(0xA9, 0x80);
    a.abs(0x8D, 0x2000);
    a.zp(0x46, 0x67);

    a.label("frame");
    a.imm(0xA9, 0);
    a.one(0xAA);
    a.abs(0x8D, 0x2001);
    a.imm(0xA9, (FIRST * 10) as u8);
    a.zp(0x85, 0x14);
    a.jmp(0x20, "ua");
    let sr = BUF + 0x100 + (RECS as u16 - 1 - PAGE_A as u16) * 10;
    for (i, r) in [(0u16, 0x4000u16), (1, 0x4002), (2, 0x4004), (3, 0x4006), (4, 0x400A), (5, 0x400C), (6, 0x400E)] {
        a.abs(0xAD, sr + i);
        a.abs(0x8D, r);
    }
    for (i, r, m) in [(7u16, 0x4003u16, 16), (8, 0x4007, 17), (9, 0x400B, 18)] {
        a.abs(0xAD, sr + i);
        a.zp(0xC5, m);
        let l = format!("k{m}");
        a.br(0xF0, &l);
        a.zp(0x85, m);
        if m == 18 { a.abs(0x8D, 0x4008); }
        a.abs(0x8D, r);
        a.label(&l);
    }
    a.imm(0xA2, 0x0F);
    a.imm(0xA0, 0);
    a.abs(0xAD, sr + 5);
    a.br(0x10, "same");
    a.imm(0xA2, 0x30);
    a.imm(0xA0, 8);
    a.label("same");
    a.zp(0x86, 19);
    a.zp(0x84, 21);
    a.label("sync");
    a.zp(0xA5, 0x67);
    a.br(0xF0, "sync");
    let c0 = a.cycles;
    a.imm(0xA9, 0);
    a.zp(0x85, 0x67);
    a.imm(0xA2, (FIRST * 10) as u8);
    a.imm(0xA9, (PAGE_A * 10) as u8);
    a.zp(0x85, 0x14);
    a.jmp(0x20, "ua");
    let one = |n: usize| (n * 94 - 1 + 6) as u32;
    a.cycles += one(PAGE_A - FIRST);
    a.imm(0xA2, 0);
    let c1 = a.cycles;
    upload(&mut a, "ub", BUF + 0x100, ((TILES - PAGE_A) * 10) as u8);
    a.cycles = c1 + ((TILES - PAGE_A) * 93 - 1) as u32;
    a.imm(0xA9, 0x80);
    a.abs(0x8D, 0x2000);
    a.imm(0xA9, 0x3F);
    a.abs(0x8D, 0x2006);
    a.imm(0xA9, 0);
    a.abs(0x8D, 0x2006);
    a.zp(0xA5, 19);
    a.abs(0x8D, 0x2007);
    a.zp(0xA5, 21);
    a.abs(0x8D, 0x2006);
    a.imm(0xA9, 8);
    a.abs(0x8D, 0x2005);
    a.imm(0xA9, 0);
    a.abs(0x8D, 0x2005);
    a.imm(0xA9, 0x20);
    a.imm(0xA0, 0x0A);
    let done = a.cycles - c0 + 8;
    assert!(t.on >= done + 2, "render on at {} but busy until {done}", t.on);
    let pad = t.on - done;
    delay(&mut a, pad);
    a.abs(0x8D, 0x2006);
    a.label("lit");
    a.abs(0x8C, 0x2001);
    let s0 = a.cycles - c0;
    a.imm(0xA0, 0);
    a.imm(0xA9, (TOP * 10) as u8);
    a.zp(0x85, 0x14);
    a.jmp(0x20, "rd");
    let rd = |n: usize| (n * 584 - 1 + 6) as u32;
    a.cycles += rd(TOP);
    a.imm(0xA9, 0x90);
    let d = a.cycles - c0 + 4;
    assert!(t.split >= d + 2, "split at {} busy until {d}", t.split);
    delay(&mut a, t.split - d);
    a.abs(0x8D, 0x2000);
    a.imm(0xA9, (PAGE_A * 10) as u8);
    a.zp(0x85, 0x14);
    a.jmp(0x20, "rd");
    a.cycles += rd(PAGE_A - TOP);
    a.imm(0xA9, (BUF >> 8) as u8 + 1);
    a.jmp(0x20, "setpage");
    a.cycles += 46;
    a.imm(0xA0, 0);
    a.imm(0xA9, ((RECS - PAGE_A) * 10) as u8);
    a.zp(0x85, 0x14);
    a.jmp(0x20, "rd");
    a.cycles += rd(RECS - PAGE_A);
    a.imm(0xA9, (BUF >> 8) as u8);
    a.jmp(0x20, "setpage");
    a.cycles += 46;
    let e = a.cycles - c0 + 3 + 8;
    assert!(t.off >= e + 2, "off at {} busy until {e}", t.off);
    delay(&mut a, t.off - e);
    a.jmp(0x4C, "frame");
    let _ = s0;

    upload(&mut a, "ua", BUF, 0);
    a.one(0x60);
    a.label("rd");
    read_record(&mut a);
    a.one(0x98);
    a.one(0x18);
    a.imm(0x69, 10);
    a.one(0xA8);
    a.zp(0xC4, 0x14);
    a.fix_far("rd");
    a.one(0x60);
    a.label("setpage");
    for i in 0..10 {
        let l = a.at(&format!("st{i}")) + 2;
        a.abs(0x8D, l);
    }
    a.one(0x60);
    a.label("clear");
    a.imm(0xA9, 0);
    a.one(0xAA);
    a.label("c2");
    a.abs(0x9D, BUF);
    a.abs(0x9D, BUF + 0x100);
    a.one(0xE8);
    a.br(0xD0, "c2");
    a.zp(0x85, 16);
    a.zp(0x85, 17);
    a.zp(0x85, 18);
    a.one(0x60);
    assert!(a.b.len() <= 0x400, "code {} bytes", a.b.len());
    a.raw(&vec![0; 0x400 - a.b.len()]);
    a.label("entry");
    a.one(0x78);
    a.one(0xD8);
    a.imm(0xA2, 0xFF);
    a.one(0x9A);
    a.imm(0xA9, 0x0E);
    a.abs(0x20, 0xC05D);
    a.imm(0xA9, 0);
    for _ in 0..5 { a.abs(0x8D, 0xA000); }
    a.imm(0xA9, 0x0F);
    for _ in 0..5 { a.abs(0x8D, 0x8000); a.one(0x4A); }
    a.imm(0xA9, 0);
    a.abs(0x8D, 0x4015);
    a.zp(0x85, 0x67);
    a.imm(0xA9, 1);
    a.zp(0x85, 0x1D);
    a.zp(0x85, 0x68);
    a.label("v1");
    a.abs(0x2C, 0x2002);
    a.br(0x10, "v1");
    a.imm(0xA9, 0);
    a.abs(0x8D, 0x2001);
    a.abs(0x8D, 0x2006);
    a.abs(0x8D, 0x2006);
    a.imm(0xA0, 0x20);
    a.one(0xAA);
    a.label("c1");
    a.abs(0x8D, 0x2007);
    a.one(0xE8);
    a.br(0xD0, "c1");
    a.one(0x88);
    a.br(0xD0, "c1");
    a.imm(0xA0, 12);
    a.label("n1");
    a.abs(0x8E, 0x2007);
    a.one(0xE8);
    a.br(0xD0, "n1");
    a.one(0x88);
    a.br(0xD0, "n1");
    for (n, hi, or) in [(1, 0x23, 0u8), (2, 0x2B, 0xAA)] {
        a.imm(0xA9, hi);
        a.abs(0x8D, 0x2006);
        a.imm(0xA9, 0xC0);
        a.abs(0x8D, 0x2006);
        a.imm(0xA2, 0);
        a.label(&format!("t{n}"));
        a.one(0x8A);
        a.imm(0x29, 0x10);
        a.br(0xF0, &format!("u{n}"));
        a.imm(0xA9, 0x55);
        a.label(&format!("u{n}"));
        a.imm(0x09, or);
        a.abs(0x8D, 0x2007);
        a.one(0xE8);
        a.imm(0xE0, 0x40);
        a.br(0xD0, &format!("t{n}"));
    }
    a.imm(0xA9, 0x3F);
    a.abs(0x8D, 0x2006);
    a.imm(0xA2, 0);
    a.abs(0x8E, 0x2006);
    a.label("p1");
    a.jmp(0xBD, "pal");
    a.abs(0x8D, 0x2007);
    a.one(0xE8);
    a.imm(0xE0, 32);
    a.br(0xD0, "p1");
    a.imm(0xA9, 0x40);
    a.abs(0x8D, 0x4017);
    a.imm(0xA9, 0x30);
    a.abs(0x8D, 0x4000);
    a.abs(0x8D, 0x4004);
    a.abs(0x8D, 0x400C);
    a.imm(0xA9, 0x80);
    a.abs(0x8D, 0x4008);
    a.imm(0xA9, 0x08);
    a.abs(0x8D, 0x4001);
    a.abs(0x8D, 0x4005);
    a.abs(0x8D, 0x400F);
    a.imm(0xA9, 0x0F);
    a.abs(0x8D, 0x4015);
    a.jmp(0x4C, "go");
    a.label("pal");
    for _ in 0..2 { a.raw(&[0x0F, 0x30, 0x0F, 0x30, 0x0F, 0x0F, 0x30, 0x30, 0x0F, 0x0F, 0x30, 0x0F, 0x0F, 0x30, 0x0F, 0x0F]); }
    let (entry, lit) = (a.at("entry"), a.at("lit"));
    let mut b = a.done();
    assert!(b.len() <= 0x600, "setup {} bytes", b.len() - 0x400);
    b.resize(0x600, 0);
    (b, entry, lit)
}

fn delay(a: &mut Asm, n: u32) {
    let mut n = n;
    if n > 14 {
        let k = ((n - 5) / 5).min(255);
        let rest = n - (2 + 5 * k - 1);
        if rest != 1 {
            a.imm(0xA2, k as u8);
            let l = format!("dl{}", a.here());
            a.label(&l);
            a.one(0xCA);
            a.br(0xD0, &l);
            a.cycles += 5 * (k - 1) - 1;
            n = rest;
        }
    }
    if n > 14 {
        delay(a, n);
    } else if n > 0 {
        a.wait(n);
    }
}
