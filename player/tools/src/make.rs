use crate::movie::*;
use crate::player::*;
use crate::real::*;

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

pub struct Times {
    pub waves: Vec<Vec<u64>>,
}

pub fn build(start: &str, m: &Mode, stream: &[u8]) -> (Run, Times) {
    let st = load(start).remove(0);
    let (q, v) = pick(&st);
    let reads = *q.reads.last().unwrap();
    let mut r = chain_to(offset(), &st, v);
    r.quiet = true;
    r.rams.clear();
    for _ in 1..reads { r.feed([0x48, 0x0C]); }
    let made = player(m);
    let (img, entry) = (made.image, made.entry);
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
    r.marks = [made.lit, made.cut, made.dark].into_iter().chain(made.waves.iter().copied()).collect();
    r.test = made.test;
    for b in stream.chunks(2) { r.feed([to_pad(b[0]), to_pad(b[1])]); }
    println!("{} bytes in {} frames, end frame {}", stream.len(), r.n.frame - f1, r.n.frame);
    let spots: Vec<usize> = r.hits.iter().enumerate().filter(|(_, h)| h.0 == made.lit).map(|x| x.0).collect();
    let mut waves = vec![];
    let mut range = std::collections::BTreeMap::<&str, (i32, i32)>::new();
    let mut steady = true;
    for (k, w) in spots.windows(2).enumerate() {
        let h = &r.hits[w[0]..w[1]];
        waves.push(h.iter().filter(|x| made.waves.contains(&x.0)).map(|x| x.1).collect());
        if k < 12 { continue; }
        let mut note = |n: &'static str, x: &(u16, u64, i16, i16)| { let d = x.2 as i32 * 341 + x.3 as i32; let e = range.entry(n).or_insert((d, d)); e.0 = e.0.min(d); e.1 = e.1.max(d); };
        note("on", &h[0]);
        let cuts: Vec<_> = h.iter().filter(|x| x.0 == made.cut).collect();
        note("cut", cuts[m.split]);
        note("dark", h.iter().find(|x| x.0 == made.dark).unwrap());
        if r.hits[w[1]].1 - h[0].1 > 29800 { steady = false; }
    }
    for (n, (a, b)) in &range { let _ = n; println!("{n}: line {} dot {} to line {} dot {}", a / 341, a % 341, b / 341, b % 341); }
    let within = |n: &str, a: i32, b: i32| range.get(n).map_or(true, |x| x.0 >= a && x.1 <= b);
    let used = r.n.frame as usize - f1 as usize;
    let want = stream.len() / m.frame();
    if used > want + 8 { steady = false; }
    let good = steady && within("on", 7 * 341 + 250, 7 * 341 + 299) && within("cut", 127 * 341 + 246, 127 * 341 + 312) && within("dark", 231 * 341 + 246, 238 * 341);
    if !good { println!("screen timing off, steady {steady}"); if std::env::var("LOOSE").is_err() { panic!("screen timing off"); } }
    (r, Times { waves })
}

pub const FRAME: f64 = 29780.5;

pub fn rhythm(start: &str, m: &Mode) -> Vec<f64> {
    let (_, t) = build(start, m, &vec![0u8; m.frame() * 40]);
    let w = &t.waves[16..36];
    let n = w[0].len();
    if n == 0 { return vec![]; }
    assert!(w.iter().all(|x| x.len() == n), "sample count changes");
    let zero = w[0][0] as f64;
    let rel: Vec<f64> = (0..n).map(|i| w.iter().enumerate().map(|(k, x)| x[i] as f64 - zero - k as f64 * FRAME).sum::<f64>() / w.len() as f64).collect();
    let off = w.iter().enumerate().flat_map(|(k, x)| { let rel = &rel; (0..n).map(move |i| (x[i] as f64 - zero - k as f64 * FRAME - rel[i]).abs()) }).fold(0.0, f64::max);
    println!("{n} samples a frame, {:.0} a second, uneven by up to {off:.1} cycles", n as f64 * 1789772.7272 / FRAME);
    rel
}
