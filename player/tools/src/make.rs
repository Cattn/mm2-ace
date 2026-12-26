use crate::movie::*;
use crate::player::*;
use crate::real::*;

pub const SPLITS: Timing = Timing { on: 3183, split: 16777, off: 28613 };

pub fn pick(st: &St) -> (St, [u8; 6]) {
    let c = st.f25.unwrap_or(0x48);
    let mut best: Option<(St, [u8; 6])> = None;
    for a in [0x08u8, 0x48] {
        for b in [0xC1u8, 0xE1] {
            let v = [a, b, c, 0x20, a & !c, b & !0x20];
            let Some(q) = st.go(v, 400) else { continue };
            if q.f25.is_some() || q.f26.is_some() || *q.reads.last().unwrap() < 4 { continue; }
            if best.as_ref().map_or(true, |x| q.n.cycles < x.0.n.cycles) { best = Some((q, v)); }
        }
    }
    best.expect("no free round")
}

pub fn build(start: &str, stream: &[u8]) -> Run {
    let st = load(start).remove(0);
    let (q, v) = pick(&st);
    let reads = *q.reads.last().unwrap();
    let mut r = chain_to(offset(), &st, v);
    r.quiet = true;
    r.rams.clear();
    for _ in 1..reads { r.feed([0x48, 0x0C]); }
    let (img, entry, lit) = player(&SPLITS);
    let n = stage1(0x0101, entry).len() as u16;
    let org = 0x01FF - n;
    let code = stage1(org, entry);
    let mut push: Vec<u8> = code.iter().rev().copied().collect();
    push.push(((org - 1) >> 8) as u8);
    push.push((org - 1) as u8);
    r.feed([0x9A, 0xEA]);
    let f0 = r.n.frame;
    for b in &push { r.feed([0xA9, *b]); }
    r.feed([0x60, 0xEA]);
    let mut k = 0;
    while r.n.pc != org { r.step(); k += 1; assert!(k < 5000, "no jump, pc {:04X} s {:02X}", r.n.pc, r.n.s); }
    assert!(r.n.ram[org as usize..0x1FF] == code[..], "code differs: {}", crate::hex(&r.n.ram[org as usize..0x200]));
    println!("own code runs at {org:04X}, frame {}, {} bytes in {} frames", r.n.frame, n, r.n.frame - f0);
    for b in img.chunks(2) { r.feed([b[0], b[1]]); }
    k = 0;
    while r.n.pc != entry { r.step(); k += 1; assert!(k < 5000, "no player, pc {:04X}", r.n.pc); }
    assert!(r.n.ram[0x200..0x800] == img[..], "player differs");
    println!("player runs at {entry:04X}, frame {}", r.n.frame);
    let f1 = r.n.frame;
    r.watch = lit;
    for b in stream.chunks(2) { r.feed([to_pad(b[0]), to_pad(b[1])]); }
    println!("{} bytes in {} frames, end frame {}", stream.len(), r.n.frame - f1, r.n.frame);
    let l = &r.seen_at[12.min(r.seen_at.len())..];
    let (a, b) = l.iter().fold((i32::MAX, 0), |m, x| { let d = x.0 as i32 * 341 + x.1 as i32; (m.0.min(d), m.1.max(d)) });
    println!("screen on between line {} dot {} and line {} dot {}", a / 341, a % 341, b / 341, b % 341);
    assert!(a >= 7 * 341 + 250 && b <= 7 * 341 + 296, "screen timing off");
    r
}
