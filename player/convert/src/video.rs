use std::io::Read;
use std::process::{Command, Stdio};

pub const W: usize = 256;
pub const H: usize = 224;
pub const COLS: usize = 32;
pub const ROWS: usize = 28;
pub const CELLS: usize = COLS * ROWS;
pub const RATE: f64 = 1789772.7272 / 29780.5;

#[derive(Clone)]
pub struct Look {
    pub threshold: f32,
    pub dither: bool,
    pub stretch: bool,
    pub invert: bool,
}

pub struct Clip {
    pub fps: f64,
    pub frames: Vec<[u64; CELLS]>,
}

pub fn probe(ffmpeg: &str, file: &str) -> (usize, usize, f64) {
    let o = Command::new(ffmpeg).args(["-hide_banner", "-i", file]).output().expect("ffmpeg not found");
    let t = String::from_utf8_lossy(&o.stderr).to_string();
    let l = t.lines().find(|l| l.contains("Video:")).expect("no video in the file").to_string();
    let mut size = (0, 0);
    let mut fps = 30.0;
    for p in l.split(|c| c == ',' || c == ' ') {
        if let Some((a, b)) = p.split_once('x') {
            if let (Ok(a), Ok(b)) = (a.parse::<usize>(), b.parse::<usize>()) { if a > 15 && b > 15 && size.0 == 0 { size = (a, b); } }
        }
    }
    for p in l.split(',') { if let Some(x) = p.trim().strip_suffix(" fps") { fps = x.parse().unwrap_or(30.0); } }
    if let Some(i) = l.find("DAR ") {
        let d: String = l[i + 4..].chars().take_while(|c| c.is_ascii_digit() || *c == ':').collect();
        if let Some((a, b)) = d.split_once(':') { if let (Ok(a), Ok(b)) = (a.parse::<f64>(), b.parse::<f64>()) { if b > 0.0 { size.0 = (size.1 as f64 * a / b).round() as usize; } } }
    }
    (size.0, size.1, fps)
}

fn pack(on: &[bool]) -> [u64; CELLS] {
    let mut o = [0u64; CELLS];
    for (c, v) in o.iter_mut().enumerate() {
        let (x0, y0) = (c % COLS * 8, c / COLS * 8);
        for y in 0..8 { for x in 0..8 { *v = *v << 1 | on[(y0 + y) * W + x0 + x] as u64; } }
    }
    o
}

const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

pub fn load(ffmpeg: &str, file: &str, look: &Look, start: f64, secs: Option<f64>) -> Clip {
    let (w, h, fps) = probe(ffmpeg, file);
    let par = 8.0 / 7.0;
    let full = W as f64 * par / H as f64;
    let have = w as f64 / h as f64;
    let (mut ow, mut oh) = (W, H);
    if have > full * 1.04 { oh = ((W as f64 * par / have / 2.0).round() * 2.0) as usize; } else if have < full / 1.04 { ow = ((H as f64 * have / par / 2.0).round() * 2.0) as usize; }
    let vf = format!("scale={ow}:{oh}:flags=area,pad={W}:{H}:(ow-iw)/2:(oh-ih)/2:black,format=gray");
    let ss = format!("{start}");
    let mut c = Command::new(ffmpeg);
    c.args(["-v", "error", "-ss", &ss, "-i", file]);
    if let Some(t) = secs { c.args(["-t", &format!("{t}")]); }
    let rate = format!("{fps}");
    c.args(["-vf", &vf, "-r", &rate, "-f", "rawvideo", "-pix_fmt", "gray", "-"]);
    let mut p = c.stdout(Stdio::piped()).stdin(Stdio::null()).spawn().unwrap();
    let mut out = p.stdout.take().unwrap();
    let mut buf = vec![0u8; W * H];
    let mut frames = vec![];
    let (mut lo, mut hi) = (0f32, 255f32);
    while out.read_exact(&mut buf).is_ok() {
        if look.stretch {
            let mut hist = [0usize; 256];
            buf.iter().for_each(|x| hist[*x as usize] += 1);
            let cut = buf.len() / 50;
            let mut s = 0;
            let a = (0..256).find(|i| { s += hist[*i]; s > cut }).unwrap() as f32;
            s = 0;
            let b = (0..256).rev().find(|i| { s += hist[*i]; s > cut }).unwrap() as f32;
            let (a, b) = if b - a < 48.0 { ((a + b) / 2.0 - 24.0, (a + b) / 2.0 + 24.0) } else { (a, b) };
            lo += (a - lo) * 0.1;
            hi += (b - hi) * 0.1;
        }
        let on: Vec<bool> = buf.iter().enumerate().map(|(i, v)| {
            let v = ((*v as f32 - lo) / (hi - lo)).clamp(0.0, 1.0);
            let t = if look.dither { (BAYER[i / W % 4][i % W % 4] as f32 + 0.5) / 16.0 + look.threshold - 0.5 } else { look.threshold };
            (v >= t) != look.invert
        }).collect();
        frames.push(pack(&on));
    }
    let _ = p.wait();
    Clip { fps, frames }
}

pub struct Plan {
    pub tiles: Vec<Vec<(usize, u64)>>,
    pub shown: Vec<[u64; CELLS]>,
    pub flip: Vec<bool>,
    pub wrong: f64,
    pub worst: f64,
    pub idle: f64,
}

pub fn schedule(clip: &Clip, tiles: usize, ahead: usize, swap: bool) -> Plan {
    let step = clip.fps / RATE;
    let total = (clip.frames.len() as f64 / step).ceil() as usize;
    let at = |k: usize| &clip.frames[((k as f64 * step) as usize).min(clip.frames.len() - 1)];
    let mut cur = [0u64; CELLS];
    let mut out = vec![];
    let mut shown = vec![];
    let mut flip = vec![];
    let mut inv = false;
    let (decay, speck) = (0.5f64, 30i64);
    let weight: Vec<i64> = (0..ahead).map(|j| (1000.0 * decay.powi(j as i32)) as i64).collect();
    let (mut sum, mut worst, mut idle) = (0u64, 0u32, 0usize);
    for k in 0..total {
        let views: Vec<&[u64; CELLS]> = (0..ahead).map(|i| at(k + 1 + i)).collect();
        if swap {
            let off = |v: &[u64; CELLS]| (0..CELLS).map(|i| (v[i] ^ cur[i]).count_ones() as usize).sum::<usize>();
            let all = CELLS * 64;
            if views.iter().all(|v| off(v) * 100 > all * 54) {
                inv = !inv;
                cur.iter_mut().for_each(|x| *x = !*x);
            }
        }
        flip.push(inv);
        let mut c: Vec<(i64, usize, u64)> = vec![];
        for i in 0..CELLS {
            if views.iter().all(|v| v[i] == cur[i]) { continue; }
            let cost = |b: u64| -> i64 { views.iter().enumerate().map(|(j, v)| { let e = (v[i] ^ b).count_ones() as i64; if e == 0 { 0 } else { (e + if v[i] == 0 || v[i] == u64::MAX { speck } else { speck / 4 }) * weight[j] } }).sum() };
            let old = cost(cur[i]);
            let mut best = (0i64, 0u64);
            let mut last = None;
            for v in &views { if last == Some(v[i]) { continue; } last = Some(v[i]); let g = old - cost(v[i]); if g > best.0 { best = (g, v[i]); } }
            if best.0 > 0 { c.push((best.0, i, best.1)); }
        }
        c.sort_by_key(|x| (-x.0, x.1));
        c.truncate(tiles);
        idle += tiles - c.len();
        for (_, i, v) in &c { cur[*i] = *v; }
        out.push(c.into_iter().map(|x| (x.1, x.2)).collect());
        let e: u32 = (0..CELLS).map(|i| (at(k + 1)[i] ^ cur[i]).count_ones()).sum();
        sum += e as u64;
        worst = worst.max(e);
        shown.push(cur);
    }
    let px = (W * H) as f64;
    Plan { wrong: sum as f64 / total as f64 / px, worst: worst as f64 / px, idle: idle as f64 / (total * tiles) as f64, tiles: out, shown, flip }
}

pub fn picture(v: &[u64; CELLS]) -> Vec<u8> {
    let mut o = vec![0u8; W * H];
    for (c, t) in v.iter().enumerate() {
        for i in 0..64 { if t >> (63 - i) & 1 == 1 { o[(c / COLS * 8 + i / 8) * W + c % COLS * 8 + i % 8] = 255; } }
    }
    o
}
