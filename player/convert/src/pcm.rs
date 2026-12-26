use std::f64::consts::PI;
use std::process::{Command, Stdio};

const FS: f64 = 44100.0;
const CPU: f64 = 1789772.7272;
const TOP: f64 = 0.5737;
const TAPS: isize = 80;

pub struct Track {
    pub waves: Vec<Vec<u8>>,
    pub noise: Vec<(u8, u8)>,
}

pub fn sound(ffmpeg: &str, file: &str, start: f64, secs: Option<f64>) -> Vec<f32> {
    let mut c = Command::new(ffmpeg);
    c.args(["-v", "error", "-ss", &format!("{start}"), "-i", file]);
    if let Some(t) = secs { c.args(["-t", &format!("{t}")]); }
    c.args(["-vn", "-ac", "1", "-ar", "44100", "-f", "f32le", "-"]);
    let o = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).output().unwrap().stdout;
    o.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}

fn one_pole(v: &[f32], f: f64) -> Vec<f32> {
    let w = (1.0 - (-2.0 * PI * f / FS).exp()) as f32;
    let mut y = 0.0;
    v.iter().map(|x| { y += (x - y) * w; y }).collect()
}

struct Band { table: Vec<f32> }

const STEP: usize = 64;

impl Band {
    fn new(cut: f64) -> Band {
        let table = (0..=(TAPS as usize * STEP)).map(|i| {
            let x = i as f64 / STEP as f64;
            let s = if i == 0 { 2.0 * cut / FS } else { (2.0 * PI * cut / FS * x).sin() / (PI * x) };
            let w = 0.42 + 0.5 * (PI * x / TAPS as f64).cos() + 0.08 * (2.0 * PI * x / TAPS as f64).cos();
            (s * w) as f32
        }).collect();
        Band { table }
    }
    fn at(&self, v: &[f32], t: f64) -> f32 {
        let c = t.floor() as isize;
        let f = t - c as f64;
        let mut s = 0.0;
        for i in 1 - TAPS..TAPS {
            let k = c + i;
            if k < 0 || k as usize >= v.len() { continue; }
            let d = ((i as f64 - f).abs() * STEP as f64 + 0.5) as usize;
            if d < self.table.len() { s += v[k as usize] * self.table[d]; }
        }
        s
    }
}

fn level(s: f64) -> f64 {
    let o = (s + 1.0) / 2.0 * TOP;
    if o < 1e-6 { 0.0 } else { 22638.0 / (159.79 / o - 100.0) }
}

fn rms(v: &[f32]) -> f64 { (v.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / v.len().max(1) as f64).sqrt() }

pub fn make(src: &[f32], frames: usize, rel: &[f64], frame: f64) -> Track {
    let n = rel.len();
    let rate = n as f64 * CPU / frame;
    let low = one_pole(src, 45.0);
    let v: Vec<f32> = src.iter().zip(&low).map(|(a, b)| a - b).collect();
    let soft = one_pole(&v, 1500.0);
    let lift = 0.3f32;
    let shaped: Vec<f32> = v.iter().zip(&soft).map(|(a, b)| a + (a - b) * lift).collect();
    let hop = (FS * 0.02) as usize;
    let loud: Vec<f64> = shaped.chunks(hop).map(|c| c.iter().fold(0f32, |m, x| m.max(x.abs())) as f64).collect();
    let mut order = loud.clone();
    order.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let peak = order.get(order.len() * 9 / 10).copied().unwrap_or(1.0).max(1e-3);
    let mut env: Vec<f64> = loud.iter().map(|x| (x / peak).max(0.05)).collect();
    for i in 1..env.len() { env[i] = env[i].max(env[i - 1] * 0.985); }
    for i in (0..env.len().saturating_sub(1)).rev() { env[i] = env[i].max(env[i + 1] * 0.8); }
    let gain = |t: f64| -> f64 {
        let x = t / hop as f64 - 0.5;
        let i = (x.max(0.0) as usize).min(env.len().saturating_sub(1));
        let j = (i + 1).min(env.len().saturating_sub(1));
        let f = (x - i as f64).clamp(0.0, 1.0);
        let e = env[i] * (1.0 - f) + env[j] * f;
        1.15 / peak * e.powf(-0.35)
    };
    let band = Band::new((rate * 0.47).min(FS * 0.45));
    let k = std::thread::available_parallelism().map_or(4, |x| x.get()).saturating_sub(1).max(1);
    let size = frames.div_ceil(k).max(1);
    let raw: Vec<Vec<f64>> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..k).map(|c| { let (band, shaped, gain) = (&band, &shaped, &gain); s.spawn(move || (c * size..((c + 1) * size).min(frames)).map(|f| rel.iter().map(|r| {
            let t = ((f as f64 - 1.0) * frame + r) / CPU * FS;
            let x = band.at(shaped, t) as f64 * gain(t.max(0.0));
            if x.abs() < 0.7 { x } else { x.signum() * (0.7 + 0.3 * ((x.abs() - 0.7) / 0.3).tanh()) }
        }).collect()).collect::<Vec<Vec<f64>>>()) }).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let mut err = 0.0;
    let waves = raw.iter().enumerate().map(|(f, r)| r.iter().enumerate().map(|(i, x)| {
        let up = ((f * n + i) as f64 / (n * 24) as f64).min(1.0);
        let want = level((x + 1.0) * up - 1.0) + err * 0.5;
        let d = want.round().clamp(0.0, 127.0);
        err = want - d;
        d as u8
    }).collect()).collect();
    let mid = Band::new(rate * 0.5);
    let per = FS / (CPU / frame);
    let noise = (0..frames).map(|f| {
        let a = ((f as f64 - 1.0).max(0.0) * per) as usize;
        let b = (a + per as usize).min(v.len());
        if a + 16 >= b { return (0, 2); }
        let (mut hi, mut lo) = (vec![], vec![]);
        for t in (a..b).step_by(3) { let l = mid.at(&v, t as f64); hi.push(v[t] - l); lo.push(l); }
        let turns = hi.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count() as f64 / hi.len() as f64;
        let g = gain((a + b) as f64 / 2.0);
        let image = rms(&lo) * 0.10;
        let h = (rms(&hi).powi(2) - image * image).max(0.0).sqrt() * g;
        ((h * 0.9 / 0.0136).round().clamp(0.0, 12.0) as u8, if turns > 0.5 { 1 } else { 2 })
    }).collect();
    Track { waves, noise }
}

pub fn play(t: &Track, rel: &[f64], frame: f64) -> Vec<f32> {
    let n = (t.waves.len() as f64 * frame / CPU * FS) as usize;
    let mut o = vec![0f32; n];
    let (mut f, mut i, mut d) = (0usize, 0usize, 0u8);
    let mut reg = 1u16;
    let mut ph = 0.0;
    for (k, o) in o.iter_mut().enumerate() {
        let c = k as f64 / FS * CPU;
        while f < t.waves.len() && f as f64 * frame + rel[i] <= c { d = t.waves[f][i]; i += 1; if i == rel.len() { i = 0; f += 1; } }
        let (v, p) = t.noise[f.min(t.noise.len() - 1)];
        ph += CPU / [4.0, 8.0, 16.0, 32.0][p as usize & 3] / FS;
        while ph >= 1.0 { ph -= 1.0; let b = (reg ^ reg >> 1) & 1; reg = reg >> 1 | b << 14; }
        let z = if reg & 1 == 0 { v as f64 } else { 0.0 };
        *o = (159.79 / (1.0 / (z / 12241.0 + d as f64 / 22638.0 + 1e-9) + 100.0)) as f32;
    }
    let (mut x0, mut y0) = (0.0, 0.0);
    for v in o.iter_mut() { let y = *v - x0 + 0.996 * y0; x0 = *v; y0 = y; *v = y * 1.6; }
    o
}
