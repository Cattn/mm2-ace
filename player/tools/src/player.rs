use crate::asm::Asm;

pub const BUF: u16 = 0x0600;
pub const CTRL: u16 = 0x0100;
pub const SIDE: u8 = 0x80;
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


#[derive(Clone, Copy, Debug)]
pub struct Mode {
    pub samples: usize,
    pub groups: usize,
    pub visible: usize,
    pub tiles: usize,
    pub early: usize,
    pub split: usize,
    pub spot: u32,
    pub on: u32,
    pub start: u32,
    pub off: u32,
}

pub const CHIP: Mode = Mode { samples: 0, groups: 45, visible: 45, tiles: 44, early: 10, split: 24, spot: 3, on: 3157, start: 12, off: 360 };
pub const VOICE: Mode = Mode { samples: 3, groups: 34, visible: 33, tiles: 34, early: 0, split: 17, spot: 7, on: 3154, start: 30, off: 0 };

impl Mode {
    pub fn arrays(&self) -> usize { if self.samples > 0 { 11 } else { 10 } }
    pub fn bytes(&self) -> usize { self.arrays() + self.samples }
    pub fn frame(&self) -> usize { self.bytes() * self.groups }
    pub fn base(&self, i: usize) -> u16 { if self.samples > 0 && i > 7 { SIDE as u16 + ((i - 8) * self.groups) as u16 } else { BUF + (i * self.groups) as u16 } }
    pub fn order(&self) -> Vec<Result<usize, usize>> {
        let picks = self.picks();
        let (mut low, mut high, mut k) = (0, 8, 0);
        (0..self.bytes()).map(|i| {
            if picks.contains(&i) { k += 1; return Err(k - 1); }
            if picks.contains(&(i ^ 1)) && high < 11 { high += 1; return Ok(high - 1); }
            low += 1;
            Ok(low - 1)
        }).collect()
    }
    pub fn picks(&self) -> Vec<usize> {
        if self.samples == 0 { vec![] } else { vec![3, 8, 13] }
    }
    pub fn side(&self) -> usize { self.tiles / 2 }
}

pub struct Made {
    pub image: Vec<u8>,
    pub entry: u16,
    pub lit: u16,
    pub test: u16,
    pub cut: u16,
    pub dark: u16,
    pub waves: Vec<u16>,
}

fn group(a: &mut Asm, m: &Mode, waves: &mut Vec<u16>) -> (u32, u32) {
    let n = m.bytes();
    let picks = m.picks();
    let c0 = a.cycles;
    let total = n as u32 / 2 * 6 + n as u32 * 46 + m.arrays() as u32 * 5 - 3 * (picks.len() > 0) as u32 + picks.len() as u32 * 6 + 18;
    let gap = if picks.is_empty() { 0 } else { total / picks.len() as u32 };
    let mut due: Option<u32> = None;
    let mut first = 0;
    let order = m.order();
    let mut spot = 0;
    let mut k = 0;
    let tick = |a: &mut Asm, due: &mut Option<u32>, w: &mut Vec<u16>| {
        if let Some(d) = *due { if a.cycles - c0 >= d { w.push(a.here()); a.abs(0x8C, 0x4011); *due = None; } }
    };
    for i in 0..n {
        if i % 2 == 0 { a.abs(0xCE, 0x4016); a.cycles += 2; tick(a, &mut due, waves); }
        let port = 0x4016 + (i % 2) as u16;
        a.abs(0xAD, port);
        tick(a, &mut due, waves);
        for _ in 0..7 {
            a.one(0x0A);
            a.abs(0x4D, port);
            tick(a, &mut due, waves);
        }
        match order[i] {
            Err(_) => {
                assert!(due.is_none());
                a.one(0xA8);
                let t = a.cycles - c0;
                if k == 0 { first = t; }
                due = Some(first + gap * k);
                k += 1;
            }
            Ok(x) => { let b = m.base(x); if b < 256 { a.raw(&[0x95, b as u8]); a.cycles += 4; } else { a.abs(0x9D, b); } }
        }
        tick(a, &mut due, waves);
        if i == m.spot as usize {
            a.abs(0xBD, CTRL);
            a.label("cut");
            a.abs(0x8D, 0x2000);
            spot = a.cycles - c0;
        }
    }
    if due.is_some() { waves.push(a.here()); a.abs(0x8C, 0x4011); }
    (a.cycles - c0, spot)
}

pub fn player(m: &Mode) -> Made {
    let mut a = Asm::new(0x0200);
    let mut waves = vec![];
    let voice = m.samples > 0;
    let q = |i: usize| m.base(10) as u8 + (m.side() + i) as u8;
    let sr = |i: usize| m.base(i) + m.groups as u16 - 1;
    let half = (m.tiles / 2) as u16;
    a.label("go");
    a.jmp(0x20, "clear");
    a.abs(0xAD, 0x2002);
    a.label("v2");
    a.abs(0x2C, 0x2002);
    a.br(0x10, "v2");
    a.imm(0xA9, 0x80);
    a.abs(0x8D, 0x2000);
    a.zp(0x46, 0x67);
    a.imm(0xA2, 0);
    a.label("frame");
    if voice {
        for (i, r) in [(0usize, 0x400Cu16), (1, 0x400E)] { a.zp(0xA5, q(i)); a.abs(0x8D, r); }
        a.zp(0xA4, q(4));
        waves.push(a.here());
        a.abs(0x8C, 0x4011);
        a.imm(0xA2, half as u8 - 1);
    } else {
        a.imm(0xA2, 0);
        a.imm(0xA9, (m.early / 2) as u8);
        a.zp(0x85, 0x14);
        a.jmp(0x20, "up");
        for (i, r) in [(0usize, 0x4000u16), (1, 0x4002), (2, 0x4004), (3, 0x4006), (4, 0x400A), (6, 0x400E)] { a.abs(0xAD, sr(i)); a.abs(0x8D, r); }
        for (i, r, z) in [(7usize, 0x4003u16, 16), (8, 0x4007, 17), (9, 0x400B, 18)] {
            a.abs(0xAD, sr(i));
            a.zp(0xC5, z);
            let l = format!("k{z}");
            a.br(0xF0, &l);
            a.zp(0x85, z);
            if z == 18 { a.abs(0x8D, 0x4008); }
            a.abs(0x8D, r);
            a.label(&l);
        }
        a.imm(0xA0, 0x0F);
        a.zp(0x84, 19);
        a.imm(0xA0, 0);
        a.zp(0x84, 21);
        a.abs(0xAD, sr(5));
        a.abs(0x8D, 0x400C);
        a.br(0x10, "same");
        a.imm(0xA0, 0x30);
        a.zp(0x84, 19);
        a.imm(0xA0, 8);
        a.zp(0x84, 21);
        a.label("same");
    }
    a.label("sync");
    a.zp(0xA5, 0x67);
    a.br(0xF0, "sync");
    let c0 = a.cycles;
    a.zp(0x46, 0x67);
    a.cycles += 0;
    if !voice { a.imm(0xA9, half as u8); a.zp(0x85, 0x14); }
    a.jmp(0x20, "up");
    let its = ((m.tiles - m.early) / 2) as u32;
    a.cycles += its * if voice { 173 } else { 168 } - 1 + 6;
    a.imm(0xA9, 0x80);
    a.abs(0x8D, 0x2000);
    a.imm(0xA9, 0x3F);
    a.abs(0x8D, 0x2006);
    a.imm(0xA9, 0);
    a.abs(0x8D, 0x2006);
    if voice { a.zp(0xA5, q(2)); } else { a.zp(0xA5, 19); }
    a.abs(0x8D, 0x2007);
    if voice { a.zp(0xA5, q(3)); } else { a.zp(0xA5, 21); }
    a.abs(0x8D, 0x2006);
    a.imm(0xA9, 8);
    a.abs(0x8D, 0x2005);
    a.imm(0xA9, 0);
    a.abs(0x8D, 0x2005);
    if voice {
        a.zp(0xA4, q(5));
        waves.push(a.here());
        a.abs(0x8C, 0x4011);
    }
    a.label("test");
    a.abs(0xCE, 0x4016);
    a.cycles += 2;
    a.abs(0xAD, 0x4016);
    a.one(0x4A);
    a.br(0xB0, "even");
    a.label("even");
    a.imm(0xA9, 0x20);
    a.imm(0xA0, 0x0A);
    let done = a.cycles - c0 + 8;
    assert!(m.on >= done + 2, "render on at {} but busy until {done}", m.on);
    delay(&mut a, m.on - done);
    a.abs(0x8D, 0x2006);
    a.label("lit");
    a.abs(0x8C, 0x2001);
    a.imm(0xA9, m.visible as u8);
    a.zp(0x85, 0x14);
    if m.start > 0 { delay(&mut a, m.start); }
    a.imm(0xA2, 0);
    a.jmp(0x20, "rd");
    if m.off > 0 { delay(&mut a, m.off); }
    a.imm(0xA9, 0);
    a.label("dark");
    a.abs(0x8D, 0x2001);
    if m.groups > m.visible {
        a.imm(0xA9, m.groups as u8);
        a.abs(0x8D, 0x0014);
        a.jmp(0x20, "rd");
    }
    a.jmp(0x4C, "frame");

    a.label("up");
    if voice {
        a.raw(&[0xB4, m.base(10) as u8]);
        waves.push(a.here());
        a.abs(0x8C, 0x4011);
    }
    for t in 0..2 {
        for i in 0..10 {
            let b = m.base(i) + t * half;
            if b < 256 { a.raw(&[0xB5, b as u8]); } else { a.abs(0xBD, b); }
            a.abs(0x8D, if i < 2 { 0x2006 } else { 0x2007 });
        }
    }
    if voice {
        a.one(0xCA);
        a.br(0x10, "up");
    } else {
        a.one(0xE8);
        a.zp(0xE4, 0x14);
        a.br(0xD0, "up");
    }
    a.one(0x60);
    a.label("rd");
    let (len, spot) = group(&mut a, m, &mut waves);
    a.one(0xE8);
    assert!(len % 2 == 0);
    a.zp(0xE4, 0x14);
    a.fix_far("rd");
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
    if voice { a.imm(0xA9, 0x0F); a.zp(0x85, q(2)); a.imm(0xA9, 0x30); a.zp(0x85, q(0)); a.imm(0xA9, 0); a.zp(0x85, q(3)); a.zp(0x85, q(4)); a.zp(0x85, q(5)); }
    a.one(0x60);
    println!("player: {} samples and {} bytes per group, {} cycles, cut at {}, code {} bytes, busy until {done} of {}", m.samples, m.bytes(), len + 10, spot, a.b.len(), m.on);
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
    a.imm(0xA2, 0);
    a.label("ct");
    a.jmp(0xBD, "ctab");
    a.abs(0x9D, CTRL);
    a.one(0xE8);
    a.imm(0xE0, m.groups as u8);
    a.br(0xD0, "ct");
    a.jmp(0x4C, "go");
    a.label("ctab");
    let c: Vec<u8> = (0..m.groups).map(|g| if g < m.split { 0x80 } else { 0x90 }).collect();
    a.raw(&c);
    a.label("pal");
    for _ in 0..2 { a.raw(&[0x0F, 0x30, 0x0F, 0x30, 0x0F, 0x0F, 0x30, 0x30, 0x0F, 0x0F, 0x30, 0x0F, 0x0F, 0x30, 0x0F, 0x0F]); }
    let at = |a: &Asm, l: &str| a.at(l);
    let (entry, lit, test, cut, dark) = (at(&a, "entry"), at(&a, "lit"), at(&a, "test"), at(&a, "cut"), at(&a, "dark"));
    let mut image = a.done();
    assert!(image.len() <= 0x600, "setup {} bytes", image.len() - 0x400);
    image.resize(0x600, 0);
    Made { image, entry, lit, test, cut, dark, waves }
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
