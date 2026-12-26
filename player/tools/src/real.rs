use mm2emu::*;

#[derive(Clone)]
pub struct St {
    pub n: Nes,
    pub f25: Option<u8>,
    pub f26: Option<u8>,
    pub ok28: bool,
    pub reads: Vec<u32>,
    pub steps: Vec<[u8; 6]>,
    pub pre: Vec<u8>,
}

pub fn crash(n: Nes) -> St {
    St { n, f25: None, f26: None, ok28: false, reads: vec![], steps: vec![], pre: vec![] }
}

pub static NOSKIP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[inline]
pub fn idle(m: &mut Nes) {
    if !matches!(m.pc, 0xC08E | 0xC0BA | 0xC0ED) || m.ram[0x1D] != 0 || m.a != 0 || m.p & 0x82 != 2 || m.need_halt || m.dmc_left != 0 || m.dmc_full || m.dmc_delay != 0 || m.fc_reset != 0 || m.fc_mode5 || m.prev_nmi_line {
        return;
    }
    if m.need_nmi || m.prev_need_nmi || NOSKIP.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let left = if m.line < 241 { (241 - m.line as i32) * 341 - m.dot as i32 } else if m.line == 261 { (242 * 341) - m.dot as i32 } else { return };
    let mut k = ((left - 60) / 18).min((29800 - m.fc_cycle as i32) / 6).min(1700);
    if k < 4 {
        return;
    }
    k -= 1;
    let t = 6 * k as u32;
    m.cycles += t as u64;
    m.fc_cycle += t;
    let mut r = t;
    while r > 0 {
        let q = m.dmc_timer as u32;
        if r < q {
            m.dmc_timer -= r as u16;
            break;
        }
        r -= q;
        m.dmc_timer = m.dmc_rate;
        m.dmc_bits -= 1;
        if m.dmc_bits == 0 {
            m.dmc_bits = 8;
        }
    }
    m.tick(18 * k as u32);
}

pub const BACK: usize = 150;
static PRE: std::sync::OnceLock<(Nes, usize, [Vec<u8>; 2])> = std::sync::OnceLock::new();

pub fn parity() -> u64 {
    std::env::var("PARITY").map_or(0, |x| x.parse().unwrap())
}

pub fn offset() -> u32 {
    std::env::var("OFFSET").map_or(89323, |x| x.parse().unwrap())
}

pub fn before() -> &'static (Nes, usize, [Vec<u8>; 2]) {
    PRE.get_or_init(|| {
        let l = crate::pads("movie/heat_ending.txt");
        let mut n = Nes::new(Rom::load(&crate::rom_path()), 0, offset(), parity());
        n.dmc_timer = 1014;
        n.nmi_fast = true;
        n.odd = std::env::var("ODD").map_or(false, |x| x == "1");
        n.eval_shift = std::env::var("SHIFT").map_or(3, |x| x.parse().unwrap());
        n.eval_keep = false;
        for i in 0..0x800 {
            n.ram[i] = if i & 4 != 0 { 0xFF } else { 0 };
        }
        let stop = l[0].len() - BACK;
        for i in 0..stop {
            n.pads = [l[0][i], l[1][i]];
            let f = n.frame;
            while n.frame == f {
                n.step();
            }
        }
        (n, stop, l)
    })
}

pub fn plain() -> Vec<u8> {
    let (_, stop, l) = before();
    l[0][*stop..l[0].len() - 2].to_vec()
}

pub fn root(v: [u8; 6]) -> Option<St> {
    root_with(&plain(), v)
}

pub fn root_with(pre: &[u8], v: [u8; 6]) -> Option<St> {
    let mut q = crash(at_crash(pre, v)?);
    q.pre = pre.to_vec();
    q.go(v, 200)
}

thread_local! {
    static LAST: std::cell::RefCell<Option<(Vec<u8>, Option<Nes>)>> = const { std::cell::RefCell::new(None) };
}

pub fn at_crash(pre: &[u8], v: [u8; 6]) -> Option<Nes> {
    let hit = LAST.with(|c| c.borrow().as_ref().filter(|x| x.0 == pre).map(|x| x.1.clone()));
    let mut m = match hit {
        Some(x) => x?,
        None => {
            let (n, _, _) = before();
            let mut m = n.clone();
            let mut ok = true;
            'p: for p in pre {
                m.pads = [*p, 0];
                let f = m.frame;
                while m.frame == f {
                    if m.pc == 0x23 || m.pc == 0xFFE0 || m.jammed {
                        ok = false;
                        break 'p;
                    }
                    idle(&mut m);
                    m.step();
                }
            }
            let r = if ok { Some(m) } else { None };
            LAST.with(|c| *c.borrow_mut() = Some((pre.to_vec(), r.clone())));
            r?
        }
    };
    for i in 0..2 {
        m.pads = if i == 0 { [v[2], v[3]] } else { [v[0], v[1]] };
        let f = m.frame;
        while m.frame == f {
            if m.pc == 0x23 {
                return if m.ram[0x23..0x27] == v[..4] { Some(m) } else { None };
            }
            if m.pc == 0xFFE0 || m.jammed {
                return None;
            }
            m.step();
        }
    }
    let f = m.frame;
    while m.frame < f + 2 {
        if m.pc == 0x23 {
            return if m.ram[0x23..0x27] == v[..4] { Some(m) } else { None };
        }
        if m.pc == 0xFFE0 || m.jammed {
            return None;
        }
        m.step();
    }
    None
}

impl St {
    pub fn fits(&self, v: &[u8; 6]) -> bool {
        self.f25.map_or(true, |x| x == v[2]) && self.f26.map_or(true, |x| x == v[3]) && v[4] == v[0] & !v[2] && v[5] == v[1] & !v[3]
    }
    pub fn m(&self) -> bool {
        self.n.pc & 0x7FF == 0x26
    }
    pub fn go(&self, v: [u8; 6], frames: u64) -> Option<St> {
        if self.m() && self.steps.len() > 0 && (!self.fits(&v) || !self.ok28) {
            return None;
        }
        if !self.m() && self.f25.map_or(false, |x| x != v[2]) {
            return None;
        }
        let mut m = self.n.clone();
        if self.steps.is_empty() {
            m.ram[0x23..0x27].copy_from_slice(&v[..4]);
        } else {
            m.ram[0x23..0x26].copy_from_slice(&v[..3]);
            m.ram[0x26] = self.f26.unwrap_or(v[3]);
            m.ram[0x27] = m.ram[0x23] & !m.ram[0x25];
            m.ram[0x28] = m.ram[0x24] & !m.ram[0x26];
        }
        m.pads = [0, 0];
        let end = m.cycles + 29780 * frames;
        let mut reads = 0u32;
        let mut low = 0;
        let (mut f25, mut f26) = (Some(m.ram[0x25]), Some(m.ram[0x26]));
        let (mut free23, mut free24) = (false, false);
        let mut late = [false; 2];
        let mut ok28 = false;
        let mut whole = false;
        while m.cycles < end && !m.jammed && m.pc != 0xFFE0 {
            idle(&mut m);
            let pc = m.pc;
            if pc == 0xD0D4 {
                whole = true;
                ok28 = false;
                late = [f25.is_none(), f26.is_none()];
            }
            if pc == 0xC0A3 || pc == 0xC0CF {
                ok28 = true;
            }
            let (o25, o26) = (m.ram[0x25], m.ram[0x26]);
            let w = if pc < 0x2000 || pc >= 0x8000 { (m.peek(pc), m.peek(pc.wrapping_add(1))) } else { (0, 0) };
            m.step();
            if pc == 0xD0F1 && whole {
                whole = false;
                reads += 1;
                free23 = true;
                free24 = true;
                if late[0] && reads > 0 {
                    f25 = None;
                }
                if late[1] {
                    f26 = None;
                }
            }
            if pc >= 0x8000 && w.0 == 0x85 && w.1 == 0x25 {
                f25 = if free23 && m.ram[0x25] == m.ram[0x23] { None } else { Some(m.ram[0x25]) };
            } else if o25 != m.ram[0x25] {
                f25 = Some(m.ram[0x25]);
            }
            if pc >= 0x8000 && w.0 == 0x85 && w.1 == 0x26 {
                f26 = if free24 && m.ram[0x26] == m.ram[0x24] { None } else { Some(m.ram[0x26]) };
            } else if o26 != m.ram[0x26] {
                f26 = Some(m.ram[0x26]);
            }
            if m.pc < 0x4000 {
                let q = m.pc & 0x7FF;
                if m.pc < 0x2000 && reads > 0 && (q == 0x20 || q == 0x26 || q == 0x23 && m.ram[0x31] == 0x23 && m.ram[0x30] != 0x40) && m.p & 4 != 0 {
                    if q != 0x23 && (!matches!(m.ram[0x20], 0xFF | 0xFE | 0xFD | 0xFC | 0xFB | 0xF9) || m.ram[0x21] != 0 || m.ram[0x22] != 0) {
                        return None;
                    }
                    let mut r = self.reads.clone();
                    r.push(reads);
                    let mut s = self.steps.clone();
                    s.push(v);
                    return Some(St { n: m, f25, f26, ok28, reads: r, steps: s, pre: self.pre.clone() });
                }
                low += 1;
                if low > 600 {
                    return None;
                }
            }
        }
        None
    }
    pub fn top(&self) -> [u8; 4] {
        let s = self.n.s as usize;
        let g = |i: usize| self.n.ram[0x100 + (s + i & 0xFF)];
        [g(1), g(2), g(3), g(4)]
    }
    pub fn info(&self) -> String {
        format!("pc {:04X} S {:02X} A {:02X} X {:02X} Y {:02X} C{} f25 {:02X?} f26 {:02X?} {} tail {} top {}", self.n.pc, self.n.s, self.n.a, self.n.x, self.n.y, self.n.p & 1, self.f25, self.f26, self.ok28, crate::hex(&self.n.ram[0x29..0x31]), crate::hex(&self.top()))
    }
}

pub fn save(path: &str, p: &[St]) {
    let t: Vec<String> = p.iter().map(|s| format!("@{} {}", crate::hex(&s.pre).replace(' ', ""), s.steps.iter().map(|v| crate::hex(v).replace(' ', "")).collect::<Vec<_>>().join(" "))).collect();
    std::fs::write(path, t.join("\n")).unwrap();
}

pub fn load(path: &str) -> Vec<St> {
    let t = std::fs::read_to_string(path).unwrap_or_default();
    let l: Vec<&str> = t.lines().filter(|x| !x.is_empty()).collect();
    std::thread::scope(|s| {
        let hs: Vec<_> = l.iter().map(|x| s.spawn(move || {
            let mut p: Option<St> = None;
            let mut pre = plain();
            for h in x.split(' ') {
                if let Some(z) = h.strip_prefix('@') {
                    pre = (0..z.len() / 2).map(|i| u8::from_str_radix(&z[i * 2..i * 2 + 2], 16).unwrap()).collect();
                    continue;
                }
                let mut v = [0u8; 6];
                for i in 0..6 {
                    v[i] = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap();
                }
                p = Some(match p { None => root_with(&pre, v)?, Some(q) => q.go(v, 300)? });
            }
            p
        })).collect();
        hs.into_iter().filter_map(|h| h.join().unwrap()).collect()
    })
}
