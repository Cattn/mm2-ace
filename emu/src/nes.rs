use std::sync::Arc;

pub struct Rom {
    pub prg: Vec<u8>,
    pub chr: Vec<u8>,
    pub mapper: u8,
}

impl Rom {
    pub fn load(path: &str) -> Arc<Rom> {
        let d = std::fs::read(path).expect("rom");
        assert_eq!(&d[..4], b"NES\x1a");
        let p = d[4] as usize * 0x4000;
        let c = d[5] as usize * 0x2000;
        Arc::new(Rom {
            prg: d[16..16 + p].to_vec(),
            chr: d[16 + p..16 + p + c].to_vec(),
            mapper: d[6] >> 4 | d[7] & 0xF0,
        })
    }
}

const DMC_RATE: [u16; 16] = [
    428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54,
];

#[derive(Clone)]
pub struct Nes {
    pub rom: Arc<Rom>,
    pub ram: [u8; 0x800],
    pub wram: Vec<u8>,
    pub ciram: [u8; 0x800],
    pub pal: [u8; 32],
    pub oam: [u8; 256],
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub s: u8,
    pub p: u8,
    pub pc: u16,
    pub cycles: u64,
    pub jammed: bool,
    pub bus: u8,
    pub mmc_sel: u8,
    pub mmc: [u8; 8],
    pub horiz: bool,
    pub single: u8,
    pub chr_ram: Vec<u8>,
    pub m1_shift: u8,
    pub m1_reg: [u8; 4],
    pub m1_last: u64,
    pub prg_map: [usize; 4],
    pub chr_map: [usize; 8],
    pub irq_latch: u8,
    pub irq_ctr: u8,
    pub irq_reload: bool,
    pub irq_en: bool,
    pub mmc_irq: bool,
    pub ctrl: u8,
    pub mask: u8,
    pub status: u8,
    pub oam_addr: u8,
    pub v: u16,
    pub t: u16,
    pub fx: u8,
    pub w: bool,
    pub ppu_buf: u8,
    pub ppu_bus: u8,
    pub line: i16,
    pub dot: i16,
    pub odd: bool,
    pub frame: u64,
    pub suppress: bool,
    pub s0_dot: i16,
    pub event: i16,
    pub nmi_line: bool,
    pub prev_nmi_line: bool,
    pub need_nmi: bool,
    pub prev_need_nmi: bool,
    pub run_irq: bool,
    pub prev_run_irq: bool,
    pub fc_cycle: u32,
    pub fc_mode5: bool,
    pub fc_inhibit: bool,
    pub fc_irq: bool,
    pub fc_reset: u8,
    pub dmc_rate: u16,
    pub dmc_timer: u16,
    pub dmc_loop: bool,
    pub dmc_irq_en: bool,
    pub dmc_irq: bool,
    pub dmc_start: u8,
    pub dmc_len: u8,
    pub dmc_addr: u16,
    pub dmc_left: u16,
    pub dmc_full: bool,
    pub dmc_bits: u8,
    pub dmc_delay: u8,
    pub dmc_run: bool,
    pub oam_run: bool,
    pub oam_page: u8,
    pub need_halt: bool,
    pub need_dummy: bool,
    pub strobe: bool,
    pub shift: [u8; 2],
    pub latch: [u8; 2],
    pub pads: [u8; 2],
    pub polls: u64,
    pub input: Arc<Vec<[u8; 2]>>,
    pub rec: usize,
    pub sub: bool,
    pub log_on: bool,
    pub log: Vec<(u64, u8, i32)>,
    pub render: bool,
    pub fb: Vec<u8>,
    pub parity: u64,
    pub eval_shift: i32,
    pub eval_keep: bool,
    pub nmi_fast: bool,
    pub last7: u64,
    pub strobe_next: Option<bool>,
}

impl Nes {
    pub fn new(rom: Arc<Rom>, ram: u8, init_dots: u32, parity: u64) -> Nes {
        let mut n = Nes {
            rom,
            ram: [ram; 0x800],
            wram: vec![0; 0x2000],
            ciram: [0; 0x800],
            pal: [0; 32],
            oam: [0; 256],
            a: 0,
            x: 0,
            y: 0,
            s: 0,
            p: 0x24,
            pc: 0,
            cycles: 0,
            jammed: false,
            bus: 0,
            mmc_sel: 0,
            mmc: [0, 2, 4, 5, 6, 7, 0, 1],
            horiz: false,
            single: 0,
            chr_ram: vec![0; 0x2000],
            m1_shift: 0x10,
            m1_reg: [0x0C, 0, 0, 0],
            m1_last: 0,
            prg_map: [0; 4],
            chr_map: [0; 8],
            irq_latch: 0,
            irq_ctr: 0,
            irq_reload: false,
            irq_en: false,
            mmc_irq: false,
            ctrl: 0,
            mask: 0,
            status: 0,
            oam_addr: 0,
            v: 0,
            t: 0,
            fx: 0,
            w: false,
            ppu_buf: 0,
            ppu_bus: 0,
            line: 0,
            dot: 0,
            odd: false,
            frame: 0,
            suppress: false,
            s0_dot: -1,
            event: 1,
            nmi_line: false,
            prev_nmi_line: false,
            need_nmi: false,
            prev_need_nmi: false,
            run_irq: false,
            prev_run_irq: false,
            fc_cycle: 0,
            fc_mode5: false,
            fc_inhibit: false,
            fc_irq: false,
            fc_reset: 0,
            dmc_rate: 428,
            dmc_timer: 428,
            dmc_loop: false,
            dmc_irq_en: false,
            dmc_irq: false,
            dmc_start: 0,
            dmc_len: 0,
            dmc_addr: 0xC000,
            dmc_left: 0,
            dmc_full: false,
            dmc_bits: 8,
            dmc_delay: 0,
            dmc_run: false,
            oam_run: false,
            oam_page: 0,
            need_halt: false,
            need_dummy: false,
            strobe: false,
            shift: [0; 2],
            latch: [0; 2],
            pads: [0; 2],
            polls: 0,
            input: Arc::new(vec![]),
            rec: 0,
            sub: false,
            log_on: false,
            log: vec![],
            render: false,
            fb: vec![0; 256 * 240],
            parity,
            eval_shift: 0,
            eval_keep: false,
            nmi_fast: false,
            last7: 0,
            strobe_next: None,
        };
        n.remap();
        n.tick(0);
        for _ in 0..init_dots {
            n.tick(1);
        }
        n.s = 0xFD;
        for _ in 0..7 {
            n.tick(3);
        }
        n.pc = n.peek(0xFFFC) as u16 | (n.peek(0xFFFD) as u16) << 8;
        n
    }

    pub fn set_input(&mut self, m: Vec<[u8; 2]>) {
        self.input = Arc::new(m);
        self.rec = 0;
        self.sub = true;
        self.pads = self.input.first().copied().unwrap_or([0; 2]);
    }

    fn next_rec(&mut self, kind: u8) {
        if self.log_on {
            let d = self.line as i32 * 341 + self.dot as i32;
            self.log.push((self.cycles, kind, d));
        }
        if self.sub {
            self.rec += 1;
            self.pads = self.input.get(self.rec).copied().unwrap_or([0; 2]);
        }
    }

    pub fn ram_hash(&self) -> u32 {
        self.ram.iter().fold(2166136261u32, |h, &b| (h ^ b as u32).wrapping_mul(16777619))
    }

    fn remap(&mut self) {
        if self.rom.mapper == 1 {
            return self.remap1();
        }
        let last = self.rom.prg.len() / 0x2000 - 1;
        let m = &self.mmc;
        let a = m[6] as usize & last;
        let b = m[7] as usize & last;
        let p = if self.mmc_sel & 0x40 == 0 {
            [a, b, last - 1, last]
        } else {
            [last - 1, b, a, last]
        };
        for i in 0..4 {
            self.prg_map[i] = p[i] * 0x2000;
        }
        let nc = (self.rom.chr.len() / 0x400).max(1);
        let c = [
            m[0] as usize & 0xFE,
            m[0] as usize | 1,
            m[1] as usize & 0xFE,
            m[1] as usize | 1,
            m[2] as usize,
            m[3] as usize,
            m[4] as usize,
            m[5] as usize,
        ];
        for i in 0..8 {
            let j = if self.mmc_sel & 0x80 != 0 { i ^ 4 } else { i };
            self.chr_map[i] = (c[j] % nc) * 0x400;
        }
    }

    fn remap1(&mut self) {
        let r = self.m1_reg;
        let last = self.rom.prg.len() / 0x4000 - 1;
        let b = r[3] as usize & 15 & last;
        let (l, h) = match r[0] >> 2 & 3 {
            2 => (0, b),
            3 => (b, last),
            _ => (b & !1, b | 1),
        };
        self.prg_map = [l * 0x4000, l * 0x4000 + 0x2000, h * 0x4000, h * 0x4000 + 0x2000];
        let n = if self.rom.chr.is_empty() { 0x2000 } else { self.rom.chr.len() } / 0x1000;
        let (c0, c1) = if r[0] & 16 == 0 {
            (r[1] as usize & !1, r[1] as usize | 1)
        } else {
            (r[1] as usize, r[2] as usize)
        };
        for i in 0..4 {
            self.chr_map[i] = c0 % n * 0x1000 + i * 0x400;
            self.chr_map[i + 4] = c1 % n * 0x1000 + i * 0x400;
        }
        self.horiz = r[0] & 3 == 3;
        self.single = if r[0] & 2 == 0 { 1 + (r[0] & 1) } else { 0 };
    }

    fn mmc1_write(&mut self, a: u16, v: u8) {
        let adj = self.cycles == self.m1_last + 1;
        self.m1_last = self.cycles;
        if v & 0x80 != 0 {
            self.m1_shift = 0x10;
            self.m1_reg[0] |= 0x0C;
            self.remap1();
            return;
        }
        if adj {
            return;
        }
        let done = self.m1_shift & 1 != 0;
        self.m1_shift = self.m1_shift >> 1 | (v & 1) << 4;
        if done {
            self.m1_reg[(a >> 13 & 3) as usize] = self.m1_shift;
            self.m1_shift = 0x10;
            self.remap1();
        }
    }

    pub fn peek(&self, a: u16) -> u8 {
        match a {
            0..=0x1FFF => self.ram[a as usize & 0x7FF],
            0x6000..=0x7FFF => self.wram[a as usize & 0x1FFF],
            0x8000..=0xFFFF => {
                let i = (a as usize - 0x8000) >> 13;
                self.rom.prg[self.prg_map[i] + (a as usize & 0x1FFF)]
            }
            _ => 0,
        }
    }

    #[inline]
    fn ciaddr(&self, a: u16) -> usize {
        let a = a as usize;
        if self.single > 0 {
            (a & 0x3FF) | (self.single as usize - 1) << 10
        } else if self.horiz {
            (a & 0x3FF) | ((a >> 1) & 0x400)
        } else {
            a & 0x7FF
        }
    }

    fn vram_read(&self, a: u16) -> u8 {
        let a = a & 0x3FFF;
        if a < 0x2000 {
            let i = self.chr_map[a as usize >> 10] + (a as usize & 0x3FF);
            if self.rom.chr.is_empty() {
                self.chr_ram[i]
            } else {
                self.rom.chr[i]
            }
        } else {
            self.ciram[self.ciaddr(a)]
        }
    }

    #[inline]
    pub fn rendering(&self) -> bool {
        self.mask & 0x18 != 0
    }

    #[inline]
    fn ppu_dot(&mut self) {
        self.dot += 1;
        if self.dot == 341 {
            self.dot = 0;
            self.line += 1;
            if self.line == 262 {
                self.line = 0;
                self.odd = !self.odd;
            }
        }
        let d = self.dot;
        if self.line < 240 {
            if d == self.s0_dot {
                self.status |= 0x40;
                self.s0_dot = -1;
            }
            if d == 1 {
                self.start_line();
            } else if d == 256 {
                if self.rendering() {
                    self.inc_y();
                }
            } else if d == 257 {
                if self.rendering() {
                    self.v = (self.v & !0x041F) | (self.t & 0x041F);
                }
            } else if d == 260 {
                self.irq_clock();
            }
        } else if self.line == 241 {
            if d == 1 {
                if !self.suppress {
                    self.status |= 0x80;
                }
                self.suppress = false;
                self.frame += 1;
                self.next_rec(0);
                self.upd_nmi();
            }
        } else if self.line == 261 {
            if d == 1 {
                self.status &= 0x1F;
                self.upd_nmi();
            } else if d == 257 {
                if self.rendering() {
                    self.v = (self.v & !0x041F) | (self.t & 0x041F);
                }
            } else if d == 260 {
                self.irq_clock();
            } else if d == 304 {
                if self.rendering() {
                    self.v = (self.v & !0x7BE0) | (self.t & 0x7BE0);
                }
            } else if d == 339 && self.odd && self.rendering() {
                self.dot = 340;
            }
        }
    }

    fn irq_clock(&mut self) {
        if !self.rendering() {
            return;
        }
        if self.irq_ctr == 0 || self.irq_reload {
            self.irq_ctr = self.irq_latch;
            self.irq_reload = false;
        } else {
            self.irq_ctr -= 1;
        }
        if self.irq_ctr == 0 && self.irq_en {
            self.mmc_irq = true;
        }
    }

    fn inc_y(&mut self) {
        if self.v & 0x7000 != 0x7000 {
            self.v += 0x1000;
        } else {
            self.v &= !0x7000;
            let mut y = (self.v & 0x03E0) >> 5;
            if y == 29 {
                y = 0;
                self.v ^= 0x0800;
            } else if y == 31 {
                y = 0;
            } else {
                y += 1;
            }
            self.v = (self.v & !0x03E0) | (y << 5);
        }
    }

    #[inline]
    fn upd_nmi(&mut self) {
        self.nmi_line = self.status & 0x80 != 0 && self.ctrl & 0x80 != 0;
    }

    fn start_line(&mut self) {
        self.s0_dot = -1;
        let l = self.line as usize;
        let h = if self.ctrl & 0x20 != 0 { 16 } else { 8 };
        let y0 = self.oam[0] as usize + 1;
        let s0 = self.status & 0x40 == 0 && self.mask & 0x18 == 0x18 && l >= y0 && l < y0 + h;
        if !s0 && !self.render {
            return;
        }
        let mut bg = [0u8; 256];
        if self.mask & 8 != 0 {
            let mut v = self.v;
            let base = (self.ctrl as u16 & 0x10) << 8;
            let fy = v >> 12;
            let mut px = -(self.fx as i32);
            while px < 256 {
                let nt = self.vram_read(0x2000 | (v & 0xFFF)) as u16;
                let at = self.vram_read(0x23C0 | (v & 0xC00) | ((v >> 4) & 0x38) | ((v >> 2) & 7));
                let sh = ((v >> 4) & 4) | (v & 2);
                let pb = (at >> sh) & 3;
                let lo = self.vram_read(base + nt * 16 + fy);
                let hi = self.vram_read(base + nt * 16 + fy + 8);
                for b in 0..8 {
                    let x = px + b;
                    if (0..256).contains(&x) {
                        let c = ((lo >> (7 - b)) & 1) | (((hi >> (7 - b)) & 1) << 1);
                        if c != 0 && (x >= 8 || self.mask & 2 != 0) {
                            bg[x as usize] = pb * 4 + c;
                        }
                    }
                }
                px += 8;
                if v & 0x1F == 31 {
                    v = (v & !0x1F) ^ 0x400;
                } else {
                    v += 1;
                }
            }
        }
        let mut sp = [0u8; 256];
        if self.mask & 0x10 != 0 && l > 0 {
            let mut cnt = 0;
            for i in 0..64 {
                if !self.render && i > 0 {
                    break;
                }
                let y = self.oam[i * 4] as usize + 1;
                if l < y || l >= y + h {
                    continue;
                }
                cnt += 1;
                if cnt > 8 {
                    break;
                }
                let tile = self.oam[i * 4 + 1] as u16;
                let at = self.oam[i * 4 + 2];
                let sx = self.oam[i * 4 + 3] as usize;
                let mut r = (l - y) as u16;
                if at & 0x80 != 0 {
                    r = h as u16 - 1 - r;
                }
                let addr = if h == 16 {
                    ((tile & 1) << 12) + (tile & 0xFE) * 16 + if r >= 8 { r + 8 } else { r }
                } else {
                    ((self.ctrl as u16 & 8) << 9) + tile * 16 + r
                };
                let lo = self.vram_read(addr);
                let hi = self.vram_read(addr + 8);
                for b in 0..8usize {
                    let x = sx + b;
                    if x > 255 {
                        break;
                    }
                    let k = if at & 0x40 != 0 { b } else { 7 - b };
                    let c = ((lo >> k) & 1) | (((hi >> k) & 1) << 1);
                    if c == 0 || (x < 8 && self.mask & 4 == 0) {
                        continue;
                    }
                    if i == 0 && s0 && bg[x] != 0 && x != 255 && self.s0_dot < 0 {
                        self.s0_dot = x as i16 + 2;
                    }
                    if sp[x] == 0 {
                        sp[x] = 0x10 + (at & 3) * 4 + c + if at & 0x20 != 0 { 0x80 } else { 0 };
                    }
                }
            }
        }
        if self.render {
            for x in 0..256 {
                let s = sp[x];
                let c = if s != 0 && (s & 0x80 == 0 || bg[x] == 0) { s & 0x1F } else { bg[x] };
                self.fb[l * 256 + x] = self.pal[c as usize] & 0x3F;
            }
        }
    }

    #[inline]
    fn next_event(&self) -> i16 {
        let d = self.dot;
        if self.line < 240 {
            let e = if d < 1 {
                1
            } else if d < 256 {
                256
            } else if d < 257 {
                257
            } else if d < 260 {
                260
            } else {
                341
            };
            if self.s0_dot > d && self.s0_dot < e {
                self.s0_dot
            } else {
                e
            }
        } else if self.line == 241 {
            if d < 1 {
                1
            } else {
                341
            }
        } else if self.line == 261 {
            for e in [1, 257, 260, 304, 339] {
                if d < e {
                    return e;
                }
            }
            341
        } else {
            341
        }
    }

    #[inline]
    pub fn tick(&mut self, dots: u32) {
        let mut rem = dots as i16;
        while rem > 0 {
            let d = self.event - self.dot;
            if rem < d {
                self.dot += rem;
                return;
            }
            self.dot = self.event - 1;
            self.ppu_dot();
            self.event = self.next_event();
            rem -= d;
        }
    }

    pub fn resync_ppu(&mut self) {
        self.event = self.next_event();
    }

    #[inline]
    fn cyc_start(&mut self) {
        self.cycles += 1;
        self.apu();
        self.tick(PRE_DOTS);
    }

    #[inline]
    fn cyc_end(&mut self) {
        self.tick(3 - PRE_DOTS);
        if self.strobe_next.is_some() && self.dmc_timer & 1 == 1 {
            let n = self.strobe_next.take().unwrap();
            self.set_strobe(n);
        }
        self.prev_need_nmi = self.need_nmi;
        if !self.prev_nmi_line && self.nmi_line {
            self.need_nmi = true;
        }
        self.prev_nmi_line = self.nmi_line;
        self.prev_run_irq = self.run_irq;
        self.run_irq = (self.fc_irq || self.dmc_irq || self.mmc_irq) && self.p & 4 == 0;
    }

    #[inline]
    fn apu(&mut self) {
        self.fc_cycle += 1;
        if self.fc_reset > 0 {
            self.fc_reset -= 1;
            if self.fc_reset == 0 {
                self.fc_cycle = 0;
            }
        }
        if !self.fc_mode5 {
            if self.fc_cycle >= 29828 {
                if !self.fc_inhibit {
                    self.fc_irq = true;
                }
                if self.fc_cycle == 29830 {
                    self.fc_cycle = 0;
                }
            }
        } else if self.fc_cycle == 37282 {
            self.fc_cycle = 0;
        }
        if self.dmc_delay > 0 {
            self.dmc_delay -= 1;
            if self.dmc_delay == 0 && !self.dmc_full && self.dmc_left > 0 {
                self.dmc_request();
            }
        }
        self.dmc_timer -= 1;
        if self.dmc_timer == 0 {
            self.dmc_timer = self.dmc_rate;
            self.dmc_bits -= 1;
            if self.dmc_bits == 0 {
                self.dmc_bits = 8;
                if self.dmc_full {
                    self.dmc_full = false;
                    if self.dmc_left > 0 {
                        self.dmc_request();
                    }
                }
            }
        }
    }

    fn dmc_request(&mut self) {
        self.dmc_run = true;
        self.need_halt = true;
        self.need_dummy = true;
    }

    fn dmc_loaded(&mut self) {
        if self.dmc_left == 0 {
            return;
        }
        self.dmc_full = true;
        self.dmc_addr = if self.dmc_addr == 0xFFFF { 0x8000 } else { self.dmc_addr + 1 };
        self.dmc_left -= 1;
        if self.dmc_left == 0 {
            if self.dmc_loop {
                self.dmc_restart();
            } else if self.dmc_irq_en {
                self.dmc_irq = true;
            }
        }
    }

    fn dmc_restart(&mut self) {
        self.dmc_addr = 0xC000 | (self.dmc_start as u16) << 6;
        self.dmc_left = (self.dmc_len as u16) * 16 + 1;
    }

    fn dma(&mut self, addr: u16) {
        self.need_halt = false;
        self.cyc_start();
        let pad = addr == 0x4016 || addr == 0x4017;
        if pad && self.dmc_run {
            self.access_read(addr);
        } else if !pad {
            self.access_read(addr);
        }
        self.cyc_end();
        let mut cnt = 0u32;
        let mut val = 0;
        let mut spins = 0u32;
        while self.dmc_run || self.oam_run {
            spins += 1;
            if spins > 20000 {
                self.dmc_run = false;
                self.oam_run = false;
                self.jammed = true;
                break;
            }
            let get = (self.cycles + self.parity) & 1 == 0;
            let halt = self.need_halt;
            let dummy = self.need_dummy;
            if halt {
                self.need_halt = false;
            } else if dummy {
                self.need_dummy = false;
            }
            self.cyc_start();
            if get {
                if self.dmc_run && !halt && !dummy {
                    self.access_read(self.dmc_addr);
                    self.cyc_end();
                    self.dmc_run = false;
                    self.dmc_loaded();
                    continue;
                } else if self.oam_run {
                    val = self.access_read((self.oam_page as u16) << 8 | (cnt >> 1) as u16);
                    cnt += 1;
                } else if !pad {
                    self.access_read(addr);
                }
            } else if self.oam_run && cnt & 1 == 1 {
                self.oam[self.oam_addr as usize] = val;
                self.oam_addr = self.oam_addr.wrapping_add(1);
                cnt += 1;
                if cnt == 512 {
                    self.oam_run = false;
                }
            } else if !pad {
                self.access_read(addr);
            }
            self.cyc_end();
        }
    }

    #[inline]
    pub fn read(&mut self, a: u16) -> u8 {
        if self.need_halt {
            self.dma(a);
        }
        self.cyc_start();
        let v = self.access_read(a);
        self.cyc_end();
        v
    }

    #[inline]
    pub fn write(&mut self, a: u16, v: u8) {
        self.cyc_start();
        self.bus = v;
        self.access_write(a, v);
        self.cyc_end();
    }

    #[inline]
    fn access_read(&mut self, a: u16) -> u8 {
        let v = match a {
            0..=0x1FFF => self.ram[a as usize & 0x7FF],
            0x2000..=0x3FFF => self.ppu_read(a & 7),
            0x4015 => {
                let r = (self.bus & 0x20)
                    | (self.fc_irq as u8) << 6
                    | (self.dmc_irq as u8) << 7
                    | ((self.dmc_left > 0) as u8) << 4;
                self.fc_irq = false;
                return r;
            }
            0x4016 | 0x4017 => {
                let i = (a & 1) as usize;
                if self.strobe {
                    self.shift[i] = 0;
                    self.latch[i] = self.pads[i];
                }
                let k = self.shift[i];
                let b = if k < 8 { self.latch[i] >> k & 1 } else { 1 };
                if !self.strobe && k < 8 {
                    self.shift[i] = k + 1;
                }
                (self.bus & 0xE0) | b
            }
            0x4000..=0x5FFF => self.bus,
            0x6000..=0x7FFF if self.rom.mapper == 1 => self.bus,
            0x6000..=0x7FFF => self.wram[a as usize & 0x1FFF],
            _ => {
                let i = (a as usize - 0x8000) >> 13;
                self.rom.prg[self.prg_map[i] + (a as usize & 0x1FFF)]
            }
        };
        self.bus = v;
        v
    }

    fn shift_now(&self) -> i32 {
        match self.eval_shift {
            9 => self.odd as i32,
            x => x,
        }
    }

    fn oam_seen(&self) -> u8 {
        let c = (self.dot as i32 + 1 + self.shift_now()).max(0) as usize;
        if c <= 64 || c == 341 {
            return 0xFF;
        }
        let y = if self.line == 261 { 239 } else { self.line as usize };
        let end = if self.line == 261 { 320 } else { c.min(256) };
        let h = if self.ctrl & 0x20 != 0 { 16 } else { 8 };
        let base = self.oam_addr as usize;
        let mut so = [0xFFu8; 32];
        let (mut si, mut oi, mut cnt, mut wr, mut val) = (0usize, base, 0, true, 0u8);
        for k in 64..end.min(256) {
            if oi >= 256 {
                oi = 0;
                wr = false;
            }
            if k & 1 == 0 {
                val = self.oam[oi & 0xFF];
                continue;
            }
            if !wr {
                if si >= 8 || !self.eval_keep {
                    val = so[(si * 4) & 0x1F];
                }
                oi += 4;
                continue;
            }
            let hit = y >= val as usize && y < val as usize + h;
            if si < 8 {
                if cnt == 0 {
                    so[si * 4] = val;
                }
                if hit && cnt == 0 {
                    oi += 1;
                    cnt = 1;
                } else if cnt > 0 {
                    so[si * 4 + cnt] = val;
                    oi += 1;
                    cnt += 1;
                    if cnt == 4 {
                        si += 1;
                        if !hit {
                            oi &= 0x1FC;
                        }
                        cnt = 0;
                    }
                } else {
                    oi = (oi + 4) & 0x1FC;
                }
            } else {
                if hit && cnt == 0 {
                    cnt = 1;
                    oi += 1;
                } else if cnt > 0 {
                    oi += 1;
                    cnt += 1;
                    if cnt == 4 {
                        if !hit {
                            oi &= 0x1FC;
                        }
                        cnt = 0;
                    }
                } else {
                    oi += 1;
                    if oi & 3 != 0 {
                        oi += 4;
                    }
                }
                val = so[(si * 4) & 0x1F];
            }
        }
        if self.line == 261 && c <= 256 {
            return so[31];
        }
        if c <= 256 {
            return val;
        }
        if c > 320 {
            return so[0];
        }
        let k = c - 1 - 256;
        so[(k >> 3) * 4 + (k & 7).min(3)]
    }

    fn ppu_read(&mut self, r: u16) -> u8 {
        match r {
            2 => {
                let mut v = (self.status & 0xE0) | (self.ppu_bus & 0x1F);
                self.w = false;
                if self.nmi_fast {
                    if self.line == 240 && self.dot >= 336 || self.line == 241 && self.dot == 0 {
                        self.suppress = true;
                        if self.line == 241 || self.dot == 340 {
                            v |= 0x80;
                        }
                    }
                } else if self.line == 241 && self.dot == 0 {
                    self.suppress = true;
                }
                self.status &= 0x7F;
                self.upd_nmi();
                self.ppu_bus = v;
                v
            }
            4 => {
                self.ppu_bus = if self.rendering() && (self.line < 240 || self.line == 261) {
                    self.oam_seen()
                } else {
                    self.oam[self.oam_addr as usize]
                };
                self.ppu_bus
            }
            7 => {
                if self.nmi_fast && self.cycles == self.last7 + 1 {
                    return self.ppu_bus;
                }
                self.last7 = self.cycles;
                let a = if self.nmi_fast && self.drawing() { self.live_v() & 0x3FFF } else { self.v & 0x3FFF };
                let r = if a >= 0x3F00 {
                    let i = a as usize & if a & 3 == 0 { 0x0F } else { 0x1F };
                    self.ppu_buf = self.vram_read(a);
                    (self.ppu_bus & 0xC0) | self.pal[i] & 0x3F
                } else {
                    let o = self.ppu_buf;
                    self.ppu_buf = self.vram_read(a);
                    o
                };
                self.inc_v();
                self.ppu_bus = r;
                r
            }
            _ => self.ppu_bus,
        }
    }

    fn set_strobe(&mut self, n: bool) {
        if self.strobe && !n {
            self.polls += 1;
            self.shift = [0; 2];
            self.latch = self.pads;
            self.next_rec(1);
        }
        self.strobe = n;
    }

    pub fn drawing(&self) -> bool {
        self.rendering() && (self.line < 240 || self.line == 261)
    }

    pub fn live_v(&self) -> u16 {
        let mut c = self.dot + 1 + self.shift_now() as i16;
        let mut v = self.v;
        let mut over = false;
        if c >= 341 {
            c -= 341;
            over = true;
        }
        let up = |v: u16| {
            if v & 0x7000 != 0x7000 {
                v + 0x1000
            } else {
                let y = (v & 0x03E0) >> 5;
                let b = v & !0x7000 & !0x03E0;
                if y == 29 { b ^ 0x0800 } else if y == 31 { b } else { b | (y + 1) << 5 }
            }
        };
        if !over && self.dot < 256 && c >= 256 {
            v = up(v);
        }
        let k = if over || c < 258 {
            2 + (c.min(256) / 8) as u16
        } else {
            v = (v & !0x041F) | (self.t & 0x041F);
            (c >= 328) as u16 + (c >= 336) as u16
        };
        let x = (v & 0x1F) + k;
        let mut r = (v & !0x1F) | (x & 0x1F);
        if x >> 5 & 1 != 0 {
            r ^= 0x0400;
        }
        r
    }

    fn inc_v(&mut self) {
        if self.nmi_fast && self.drawing() {
            self.inc_y();
            return;
        }
        self.v = (self.v + if self.ctrl & 4 != 0 { 32 } else { 1 }) & 0x7FFF;
    }

    fn access_write(&mut self, a: u16, v: u8) {
        match a {
            0..=0x1FFF => self.ram[a as usize & 0x7FF] = v,
            0x2000..=0x3FFF => {
                self.ppu_bus = v;
                match a & 7 {
                    0 => {
                        self.ctrl = v;
                        self.t = (self.t & !0x0C00) | (v as u16 & 3) << 10;
                        self.upd_nmi();
                    }
                    1 => self.mask = v,
                    3 => self.oam_addr = v,
                    4 => {
                        self.oam[self.oam_addr as usize] = v;
                        self.oam_addr = self.oam_addr.wrapping_add(1);
                    }
                    5 => {
                        if !self.w {
                            self.t = (self.t & !0x1F) | (v as u16 >> 3);
                            self.fx = v & 7;
                        } else {
                            self.t = (self.t & !0x73E0) | (v as u16 & 7) << 12 | (v as u16 & 0xF8) << 2;
                        }
                        self.w = !self.w;
                    }
                    6 => {
                        if !self.w {
                            self.t = (self.t & 0x00FF) | (v as u16 & 0x3F) << 8;
                        } else {
                            self.t = (self.t & 0xFF00) | v as u16;
                            self.v = self.t;
                        }
                        self.w = !self.w;
                    }
                    7 => {
                        let a = if self.nmi_fast && self.drawing() {
                            let c = self.dot + 1 + self.shift_now() as i16;
                            let v = self.live_v();
                            if self.mask & 8 != 0 && !(257..=320).contains(&c) { 0x2000 | v & 0x0FFF } else { v & 0x3FFF }
                        } else {
                            self.v & 0x3FFF
                        };
                        if a >= 0x3F00 {
                            let i = a as usize & 0x1F;
                            self.pal[i] = v & 0x3F;
                            if i & 3 == 0 {
                                self.pal[i ^ 0x10] = v & 0x3F;
                            }
                        } else if a >= 0x2000 {
                            let i = self.ciaddr(a);
                            self.ciram[i] = v;
                        } else if self.rom.chr.is_empty() {
                            let i = self.chr_map[a as usize >> 10] + (a as usize & 0x3FF);
                            self.chr_ram[i] = v;
                        }
                        self.inc_v();
                    }
                    _ => {}
                }
            }
            0x4010 => {
                self.dmc_irq_en = v & 0x80 != 0;
                self.dmc_loop = v & 0x40 != 0;
                self.dmc_rate = DMC_RATE[v as usize & 15];
                if !self.dmc_irq_en {
                    self.dmc_irq = false;
                }
            }
            0x4012 => self.dmc_start = v,
            0x4013 => self.dmc_len = v,
            0x4014 => {
                self.oam_page = v;
                self.oam_run = true;
                self.need_halt = true;
            }
            0x4015 => {
                self.dmc_irq = false;
                if v & 0x10 == 0 {
                    self.dmc_left = 0;
                } else if self.dmc_left == 0 {
                    self.dmc_restart();
                    self.dmc_delay = if (self.cycles + self.parity) & 1 == 0 { 2 } else { 3 };
                }
            }
            0x4016 => {
                let n = v & 1 != 0;
                if self.nmi_fast {
                    self.strobe_next = Some(n);
                } else {
                    self.set_strobe(n);
                }
            }
            0x4017 => {
                self.fc_mode5 = v & 0x80 != 0;
                self.fc_inhibit = v & 0x40 != 0;
                if self.fc_inhibit {
                    self.fc_irq = false;
                }
                self.fc_reset = if (self.cycles + self.parity) & 1 == 0 { 3 } else { 4 };
            }
            0x6000..=0x7FFF => self.wram[a as usize & 0x1FFF] = v,
            0x8000..=0xFFFF if self.rom.mapper == 1 => self.mmc1_write(a, v),
            0x8000..=0xFFFF => match (a >> 13 & 3, a & 1) {
                (0, 0) => {
                    self.mmc_sel = v;
                    self.remap();
                }
                (0, _) => {
                    self.mmc[self.mmc_sel as usize & 7] = v;
                    self.remap();
                }
                (1, 0) => self.horiz = v & 1 != 0,
                (2, 0) => self.irq_latch = v,
                (2, _) => {
                    self.irq_ctr = 0;
                    self.irq_reload = true;
                }
                (3, 0) => {
                    self.irq_en = false;
                    self.mmc_irq = false;
                }
                (3, _) => self.irq_en = true,
                _ => {}
            },
            _ => {}
        }
    }
}

pub const PRE_DOTS: u32 = 1;
