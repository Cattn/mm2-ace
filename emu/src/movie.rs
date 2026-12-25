use crate::nes::Nes;

pub fn pad(s: &str) -> u8 {
    let b = s.as_bytes();
    let map = [4, 5, 6, 7, 3, 2, 1, 0];
    let mut r = 0;
    for i in 0..8.min(b.len()) {
        if b[i] != b'.' && b[i] != b' ' {
            r |= 1 << map[i];
        }
    }
    r
}

pub fn pad_str(p: u8) -> String {
    let map = [4, 5, 6, 7, 3, 2, 1, 0];
    let n = b"UDLRSsBA";
    (0..8).map(|i| if p >> map[i] & 1 != 0 { n[i] as char } else { '.' }).collect()
}

pub fn game_byte(p: u8) -> u8 {
    p.reverse_bits()
}

pub fn load_fm2(path: &str) -> Vec<[u8; 2]> {
    let map = [7, 6, 5, 4, 3, 2, 1, 0];
    let f = |s: &str| {
        let b = s.as_bytes();
        (0..8.min(b.len())).fold(0u8, |r, i| if b[i] != b'.' && b[i] != b' ' { r | 1 << map[i] } else { r })
    };
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| l.starts_with('|'))
        .map(|l| {
            let v: Vec<&str> = l.split('|').collect();
            [f(v[2]), f(v[3])]
        })
        .collect()
}

pub fn load_bk2_log(path: &str) -> Vec<[u8; 2]> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| l.starts_with('|'))
        .map(|l| {
            let v: Vec<&str> = l.split('|').collect();
            [pad(v[2]), pad(v[3])]
        })
        .collect()
}

impl Nes {
    pub fn run_frame(&mut self, r: [u8; 2]) {
        self.pads = r;
        let f = self.frame;
        while self.frame == f {
            self.step();
        }
    }
    pub fn save_png(&self, path: &str) {
        write_png(path, &self.fb);
    }
}

const PAL: [u32; 64] = [
    0x666666, 0x002A88, 0x1412A7, 0x3B00A4, 0x5C007E, 0x6E0040, 0x6C0600, 0x561D00, 0x333500, 0x0B4800, 0x005200,
    0x004F08, 0x00404D, 0, 0, 0, 0xADADAD, 0x155FD9, 0x4240FF, 0x7527FE, 0xA01ACC, 0xB71E7B, 0xB53120, 0x994E00,
    0x6B6D00, 0x388700, 0x0C9300, 0x008F32, 0x007C8D, 0, 0, 0, 0xFFFEFF, 0x64B0FF, 0x9290FF, 0xC676FF, 0xF36AFF,
    0xFE6ECC, 0xFE8170, 0xEA9E22, 0xBCBE00, 0x88D800, 0x5CE430, 0x45E082, 0x48CDDE, 0x4F4F4F, 0, 0, 0xFFFEFF,
    0xC0DFFF, 0xD3D2FF, 0xE8C8FF, 0xFBC2FF, 0xFEC4EA, 0xFECCC5, 0xF7D8A5, 0xE4E594, 0xCFEF96, 0xBDF4AB, 0xB3F3CC,
    0xB5EBF2, 0xB8B8B8, 0, 0,
];

fn crc(d: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in d {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { c >> 1 ^ 0xEDB88320 } else { c >> 1 };
        }
    }
    !c
}

pub fn write_png(path: &str, fb: &[u8]) {
    let mut raw = vec![];
    for y in 0..240 {
        raw.push(0);
        for x in 0..256 {
            let c = PAL[fb[y * 256 + x] as usize & 63];
            raw.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8]);
        }
    }
    let mut z = vec![0x78, 1];
    let n = raw.chunks(65535).count();
    for (i, c) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == n) as u8);
        z.extend_from_slice(&(c.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
        z.extend_from_slice(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&(b << 16 | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |t: &[u8], d: &[u8]| {
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        let mut k = t.to_vec();
        k.extend_from_slice(d);
        out.extend_from_slice(&k);
        out.extend_from_slice(&crc(&k).to_be_bytes());
    };
    chunk(b"IHDR", &[0, 0, 1, 0, 0, 0, 0, 240, 8, 2, 0, 0, 0]);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    std::fs::write(path, out).unwrap();
}
