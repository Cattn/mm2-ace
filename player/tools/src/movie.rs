use crate::real::*;
use mm2emu::*;

pub struct Run {
    pub n: Nes,
    pub recs: Vec<([u8; 2], u32, u64)>,
    pub rams: Vec<[u8; 0x800]>,
    seen: usize,
    pub quiet: bool,
    pub polls: usize,
    pub marks: Vec<u16>,
    pub hits: Vec<(u16, u64, i16, i16)>,
    pub test: u16,
}

impl Run {
    pub fn new(off: u32) -> Run {
        let mut n = Nes::new(Rom::load(&crate::rom_path()), 0, off, crate::real::parity());
        n.dmc_timer = 1014;
        n.nmi_fast = true;
        n.odd = false;
        n.eval_shift = 3;
        n.eval_keep = false;
        for i in 0..0x800 {
            n.ram[i] = if i & 4 != 0 { 0xFF } else { 0 };
        }
        n.log_on = true;
        Run { n, recs: vec![], rams: vec![], seen: 0, quiet: false, polls: 0, marks: vec![], hits: vec![], test: 0 }
    }
    pub fn step(&mut self) {
        if !self.marks.is_empty() && self.n.pc < 0x800 && self.marks.contains(&self.n.pc) { self.hits.push((self.n.pc, self.n.cycles, self.n.line as i16, self.n.dot as i16)); }
        self.n.step();
        if self.n.log.len() > self.seen {
            let h = if self.quiet { 0 } else { self.n.ram_hash() };
            for i in self.seen..self.n.log.len() {
                self.recs.push((self.n.pads, h, self.n.log[i].0));
                if self.n.log[i].1 == 1 { self.polls += 1; }
                if !self.quiet && self.recs.len() > 26600 { self.rams.push(self.n.ram); }
            }
            self.seen = self.n.log.len();
        }
    }
    pub fn frame(&mut self, p: [u8; 2]) {
        self.n.pads = p;
        let f = self.n.frame;
        while self.n.frame == f {
            self.step();
        }
    }
    pub fn read(&mut self, p: [u8; 2]) {
        while self.n.pc != 0xD0D4 {
            self.step();
        }
        self.n.pads = p;
        while self.n.pc != 0xD0F1 {
            self.step();
        }
    }
    pub fn feed(&mut self, p: [u8; 2]) {
        self.n.pads = p;
        let k = self.polls;
        while self.polls == k {
            assert!(!self.n.jammed && self.n.pc != 0xFFE0, "stopped at {:04X} frame {}", self.n.pc, self.n.frame);
            if self.test != 0 && self.n.pc == self.test {
                self.n.pads = [0xFE; 2];
                self.step();
                self.step();
                self.n.pads = p;
                self.polls = k;
                continue;
            }
            self.step();
        }
    }
    pub fn write(&self, path: &str) {
        let mut s = String::new();
        for (p, _, _) in &self.recs {
            s += &format!("|..|{}|{}|\n", mm2emu::movie::pad_str(p[0]), mm2emu::movie::pad_str(p[1]));
        }
        std::fs::write(path, s).unwrap();
        let h: Vec<String> = self.recs.iter().map(|r| format!("{:08X} {}", r.1, r.2)).collect();
        std::fs::write(format!("{path}.ram"), self.rams.concat()).unwrap();
        std::fs::write(format!("{path}.hash"), h.join("\n")).unwrap();
    }
}

pub fn chain(off: u32, st: &St) -> Run {
    chain_to(off, st, [0; 6])
}

pub fn chain_to(off: u32, st: &St, then: [u8; 6]) -> Run {
    let l = crate::pads("movie/heat_ending.txt");
    let mut r = Run::new(off);
    let s = &st.steps;
    for i in 0..l[0].len() - BACK {
        r.frame([l[0][i], l[1][i]]);
    }
    for p in &st.pre {
        r.frame([*p, 0]);
    }
    r.frame([s[0][2], s[0][3]]);
    r.n.pads = [s[0][0], s[0][1]];
    while r.n.pc != 0x23 {
        r.step();
    }
    for (i, c) in st.reads.iter().enumerate() {
        let nx = s.get(i + 1).copied().unwrap_or(then);
        for j in 0..*c {
            let p = if j + 1 == *c { [nx[0], nx[1]] } else if j + 2 == *c { [nx[2], nx[3]] } else { [0, 0] };
            r.read(p);
        }
    }
    r
}
