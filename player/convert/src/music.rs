use std::f32::consts::PI;
use std::process::{Command, Stdio};

pub const FS: usize = 22050;
const CPU: f64 = 1789772.7272;
const LOW: i32 = 28;
const HIGH: i32 = 100;
const NOTES: usize = (HIGH - LOW) as usize;
const NFFT_MID: usize = 4096;
const WIN_MID: usize = 2048;
const NFFT_BASS: usize = 8192;
const WIN_BASS: usize = 4096;
const NFFT_FAST: usize = 1024;
const MID_BINS: usize = 1536;
const BASS_BINS: usize = 320;

pub fn sound(ffmpeg: &str, file: &str, start: f64, secs: Option<f64>) -> (Vec<f32>, Vec<f32>) {
    let mut c = Command::new(ffmpeg);
    c.args(["-v", "error", "-ss", &format!("{start}"), "-i", file]);
    if let Some(t) = secs { c.args(["-t", &format!("{t}")]); }
    c.args(["-vn", "-ac", "2", "-ar", &FS.to_string(), "-f", "s16le", "-"]);
    let o = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).output().unwrap().stdout;
    o.chunks_exact(4).map(|b| {
        let (l, r) = (i16::from_le_bytes([b[0], b[1]]) as f32 / 65536.0, i16::from_le_bytes([b[2], b[3]]) as f32 / 65536.0);
        (l + r, l - r)
    }).unzip()
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j ^= bit;
        if i < j { re.swap(i, j); im.swap(i, j); }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * PI / len as f32;
        let (wlr, wli) = (ang.cos(), ang.sin());
        for i in (0..n).step_by(len) {
            let (mut wr, mut wi) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (ur, ui) = (re[i + k], im[i + k]);
                let vr = re[i + k + len / 2] * wr - im[i + k + len / 2] * wi;
                let vi = re[i + k + len / 2] * wi + im[i + k + len / 2] * wr;
                re[i + k] = ur + vr;
                im[i + k] = ui + vi;
                re[i + k + len / 2] = ur - vr;
                im[i + k + len / 2] = ui - vi;
                let nr = wr * wlr - wi * wli;
                wi = wr * wli + wi * wlr;
                wr = nr;
            }
        }
        len <<= 1;
    }
}

fn hann(n: usize) -> Vec<f32> {
    (0..n).map(|i| (0.5 - 0.5 * (2.0 * PI * (i as f32 + 0.5) / n as f32).cos()) * 2.0 / n as f32).collect()
}

fn spec_slice(s: &[f32], center: usize, win: &[f32], nfft: usize, bins: usize) -> Vec<f32> {
    let mut re = vec![0.0f32; nfft];
    let mut im = vec![0.0f32; nfft];
    let half = win.len() as isize / 2;
    let start = center as isize - half;
    let a = (-start).clamp(0, win.len() as isize) as usize;
    let b = (s.len() as isize - start).clamp(a as isize, win.len() as isize) as usize;
    let base = (start + a as isize).max(0) as usize;
    for i in a..b { re[i] = s[base + i - a] * win[i]; }
    fft(&mut re, &mut im);
    (0..bins).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt()).collect()
}

fn hz(m: i32) -> f64 { 440.0 * 2f64.powf((m - 69) as f64 / 12.0) }

fn spread<T: Send, F: Fn(usize) -> T + Sync>(n: usize, f: F) -> Vec<T> {
    let k = std::thread::available_parallelism().map_or(4, |x| x.get()).saturating_sub(1).max(1);
    let size = n.div_ceil(k).max(1);
    std::thread::scope(|s| {
        let h: Vec<_> = (0..k).map(|t| { let f = &f; s.spawn(move || (t * size..((t + 1) * size).min(n)).map(f).collect::<Vec<T>>()) }).collect();
        h.into_iter().flat_map(|x| x.join().unwrap()).collect()
    })
}

fn med3(a: f32, b: f32, c: f32) -> f32 {
    a.max(b).min(c).max(a.min(b))
}

fn med9(mut v: [f32; 9]) -> f32 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[4]
}

fn hpss(mag: &[Vec<f32>], f_stride: usize, p_bias: f32) -> (Vec<Vec<f32>>, Vec<Vec<f32>>) {
    let nt = mag.len();
    if nt == 0 { return (vec![], vec![]); }
    let nb = mag[0].len();
    let out: Vec<(Vec<f32>, Vec<f32>)> = spread(nt, |t| {
        let mut harm = vec![0.0f32; nb];
        let mut perc = vec![0.0f32; nb];
        let mut h_med = vec![0.0f32; nb];
        let t1 = t.saturating_sub(1);
        let t3 = (t + 1).min(nt - 1);
        for b in 0..nb { h_med[b] = med3(mag[t1][b], mag[t][b], mag[t3][b]); }
        let row = &mag[t];
        for b in 0..nb {
            let mut arr = [0.0f32; 9];
            for (idx, d) in (-4isize..=4).enumerate() {
                let bb = (b as isize + d * f_stride as isize).clamp(0, nb as isize - 1) as usize;
                arr[idx] = row[bb];
            }
            let p = med9(arr);
            let h = h_med[b];
            let hh = h * h;
            let pp = p * p;
            harm[b] = row[b] * (hh / (hh + p_bias * pp + 1e-12));
            perc[b] = row[b] * (pp / (hh + pp + 1e-12));
        }
        (harm, perc)
    });
    out.into_iter().unzip()
}

fn sharpen_peaks(spec: &[f32], bg: &[f32], tilt: Option<&[f32]>, skirt: f32) -> Vec<f32> {
    let n = spec.len();
    let mut prom = vec![0.0f32; n];
    for b in 1..n - 1 {
        let g = tilt.map_or(1.0, |t| t[b]);
        prom[b] = ((spec[b] - 0.30 * bg[b]).max(0.0) * g).powf(0.75);
    }
    let mut pk = vec![0.0f32; n];
    for b in 1..n - 1 {
        if prom[b] >= prom[b - 1] && prom[b] >= prom[b + 1] {
            pk[b] = prom[b];
        } else {
            pk[b] = prom[b] * skirt;
        }
    }
    pk
}

fn peak_at(pk: &[f32], nfft: usize, freq: f32, tol_semi: f32) -> f32 {
    let f_lo = freq * 2.0f32.powf(-tol_semi / 12.0);
    let f_hi = freq * 2.0f32.powf(tol_semi / 12.0);
    let b0 = ((f_lo * nfft as f32 / FS as f32).floor() as usize).clamp(1, pk.len() - 1);
    let b1 = ((f_hi * nfft as f32 / FS as f32).ceil() as usize).clamp(b0, pk.len() - 1);
    let mut mx = 0.0f32;
    for b in b0..=b1 {
        if pk[b] > mx { mx = pk[b]; }
    }
    mx
}

fn notch_harmonics(spec: &mut [f32], nfft: usize, midi: i32, nharm: usize, gain: f32) {
    let f0 = hz(midi) as f32;
    for h in 1..=nharm {
        let fh = f0 * h as f32;
        if fh > 8000.0 { break; }
        let f_lo = fh * 2.0f32.powf(-0.42 / 12.0);
        let f_hi = fh * 2.0f32.powf(0.42 / 12.0);
        let b0 = ((f_lo * nfft as f32 / FS as f32).floor() as usize).clamp(1, spec.len() - 1);
        let b1 = ((f_hi * nfft as f32 / FS as f32).ceil() as usize).clamp(b0, spec.len() - 1);
        for b in b0..=b1 { spec[b] *= gain; }
    }
}

fn lead_salience(pk: &[f32], lo: i32, hi: i32) -> Vec<f32> {
    let w = [1.45f32, 1.00, 0.78, 0.58, 0.42, 0.30];
    let mut out = vec![0.0f32; NOTES];
    let mut e1_arr = vec![0.0f32; NOTES];
    let mut odd_arr = vec![0.0f32; NOTES];
    for m in lo..=hi {
        let f0 = hz(m) as f32;
        let mut e = [0.0f32; 6];
        let mut raw = 0.0f32;
        let mut wsum = 0.0f32;
        for h in 0..6 {
            let fh = f0 * (h + 1) as f32;
            if fh > 8000.0 { break; }
            e[h] = peak_at(pk, NFFT_MID, fh, 0.32);
            raw += w[h] * e[h];
            wsum += w[h];
        }
        if wsum > 0.0 { raw /= wsum; }
        let odd = (e[0] + 0.80 * e[2] + 0.50 * e[4]) / 2.30;
        let even = (e[1] + 0.70 * e[3] + 0.40 * e[5]) / 2.10;
        let f0_fac = (e[0] / (0.45 * e[1] + 1e-6)).clamp(0.15, 1.0).powf(0.60);
        let oe_fac = (odd / (0.85 * even + 1e-6)).clamp(0.18, 1.0).powf(0.65);
        let idx = (m - LOW) as usize;
        e1_arr[idx] = e[0];
        odd_arr[idx] = odd;
        out[idx] = (raw * f0_fac * oe_fac).max(0.0);
    }
    let raw_s = out.clone();
    let oct_start = 72.max(lo + 12);
    for m in oct_start..=hi {
        let idx = (m - LOW) as usize;
        let sub_idx = (m - 12 - LOW) as usize;
        let s_m = raw_s[idx];
        let odd_sub = odd_arr[sub_idx];
        let thr = if m >= 79 { 0.16 } else { 0.27 };
        let ex_oct = (odd_sub - thr * e1_arr[idx]).max(0.0);
        let hi_boost = if m >= 79 { 1.50 } else { 0.82 };
        let ex_fifth = if m >= 79 && m - 19 >= lo {
            let f_idx = (m - 19 - LOW) as usize;
            (odd_arr[f_idx] - 0.35 * e1_arr[idx]).max(0.0) * 0.45
        } else {
            0.0
        };
        out[idx] = (s_m - hi_boost * ex_oct - ex_fifth).max(0.0);
    }
    out
}

fn bass_salience(pk: &[f32]) -> Vec<f32> {
    let w = [1.65f32, 1.10, 0.58, 0.30];
    let mut out = vec![0.0f32; NOTES];
    for m in 28..=58 {
        let f0 = hz(m) as f32;
        let mut e = [0.0f32; 4];
        let mut raw = 0.0f32;
        let mut wsum = 0.0f32;
        for h in 0..4 {
            let fh = f0 * (h + 1) as f32;
            if fh > 820.0 { break; }
            e[h] = peak_at(pk, NFFT_BASS, fh, 0.30);
            raw += w[h] * e[h];
            wsum += w[h];
        }
        if wsum > 0.0 { raw /= wsum; }
        let f0_fac = (e[0] / (0.28 * e[1] + 1e-6)).clamp(0.22, 1.0).sqrt();
        let sub_pen = if m >= 40 {
            let s1 = peak_at(pk, NFFT_BASS, 0.5 * f0, 0.30);
            let s3 = peak_at(pk, NFFT_BASS, 1.5 * f0, 0.30);
            0.45 * (s1 * s3).sqrt()
        } else {
            0.0
        };
        out[(m - LOW) as usize] = (raw * f0_fac - sub_pen).max(0.0);
    }
    out
}

fn local_keys(lead_s: &[Vec<f32>], bass_s: &[Vec<f32>], bt: &[usize], grid: &[(usize, usize)]) -> Vec<(usize, bool)> {
    let nb = bt.len().max(1);
    let mut b_chroma = vec![[0.0f32; 12]; nb];
    let stft_len = lead_s.len();
    for bi in 0..nb {
        let f0 = bt[bi];
        let f1 = if bi + 1 < nb { bt[bi + 1] } else { f0 + 26 };
        let s0 = (f0 / 2).min(stft_len.saturating_sub(1));
        let s1 = (f1 / 2).min(stft_len).max(s0 + 1);
        for s in s0..s1 {
            let l_max = lead_s[s][(57 - LOW) as usize..(85 - LOW) as usize].iter().copied().fold(0.0f32, f32::max);
            let b_max = bass_s[s][(31 - LOW) as usize..(55 - LOW) as usize].iter().copied().fold(0.0f32, f32::max);
            for m in 57..85 {
                let v = lead_s[s][(m - LOW) as usize];
                if v > l_max * 0.55 { b_chroma[bi][(m.rem_euclid(12)) as usize] += v; }
            }
            for m in 31..55 {
                let v = bass_s[s][(m - LOW) as usize];
                if v > b_max * 0.65 { b_chroma[bi][(m.rem_euclid(12)) as usize] += v * 0.45; }
            }
        }
    }
    let shape = [
        [6.35f32, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88],
        [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17],
    ];
    let flat = |v: &[f32; 12]| -> [f32; 12] {
        let m = v.iter().sum::<f32>() / 12.0;
        let d = v.iter().map(|x| (x - m).powi(2)).sum::<f32>().sqrt().max(1e-6);
        let mut o = [0.0f32; 12];
        for i in 0..12 { o[i] = (v[i] - m) / d; }
        o
    };
    let prof: Vec<[f32; 12]> = (0..24).map(|k| {
        let q = flat(&shape[k / 12]);
        let r = k % 12;
        let mut p = [0.0f32; 12];
        for i in 0..12 { p[(i + r) % 12] = q[i]; }
        p
    }).collect();
    let mut scores = vec![[0.0f32; 24]; nb];
    for bi in 0..nb {
        let mut sm = [0.0f32; 12];
        let a = bi.saturating_sub(14);
        let b = (bi + 14).min(nb - 1);
        for j in a..=b {
            let w = 1.0 - (j as f32 - bi as f32).abs() / 16.0;
            for c in 0..12 { sm[c] += b_chroma[j][c] * w; }
        }
        let h = flat(&sm);
        for k in 0..24 {
            scores[bi][k] = (0..12).map(|c| h[c] * prof[k][c]).sum();
        }
    }
    let mut dp = vec![0.0f32; 24];
    let mut back = vec![[0u8; 24]; nb];
    for bi in 0..nb {
        let mut next = vec![f32::MIN; 24];
        for k in 0..24 {
            let mut best = (0usize, f32::MIN);
            for p in 0..24 {
                let c = if p == k { 0.0 } else { 14.0 };
                let v = dp[p] - c;
                if v > best.1 { best = (p, v); }
            }
            next[k] = best.1 + scores[bi][k];
            back[bi][k] = best.0 as u8;
        }
        dp = next;
    }
    let mut cur = dp.iter().enumerate().max_by(|a, b| a.1.partial_cmp(b.1).unwrap()).unwrap().0;
    let mut b_keys = vec![(0usize, false); nb];
    for bi in (0..nb).rev() {
        b_keys[bi] = (cur % 12, cur >= 12);
        cur = back[bi][cur] as usize;
    }
    grid.iter().map(|&(a, _)| {
        let idx = bt.partition_point(|&x| x <= a).saturating_sub(1).min(nb - 1);
        b_keys[idx]
    }).collect()
}

fn key_weight(midi: i32, root: usize, is_minor: bool) -> f32 {
    let pc = (midi - root as i32).rem_euclid(12);
    if is_minor {
        match pc {
            0 | 2 | 3 | 5 | 7 | 8 | 10 => 1.0,
            11 => 0.96,
            _ => 0.76,
        }
    } else {
        match pc {
            0 | 2 | 4 | 5 | 7 | 9 | 11 => 1.0,
            _ => 0.76,
        }
    }
}

fn track(sal: &[Vec<f32>], lo: i32, hi: i32, rest: f32, jump: f32, leap: f32, middle: f32, bend: f32, on_mod: &[f32]) -> Vec<Option<i32>> {
    let n = (hi - lo) as usize;
    let t = sal.len();
    let far = |i: usize| ((lo + i as i32) as f32 - middle).abs().max(8.0) - 8.0;
    let mut score = vec![0f32; n + 1];
    let mut back = vec![vec![0u16; n + 1]; t];
    for k in 0..t {
        let jm = jump * on_mod[k];
        let mut next = vec![0f32; n + 1];
        for i in 0..=n {
            let gain = if i == n { rest } else { sal[k][(lo - LOW) as usize + i] - far(i) * bend };
            let mut b = (0, f32::MIN);
            for j in 0..=n {
                let c = if i == j { 0.0 } else if i == n || j == n { jm } else {
                    let d = (i as f32 - j as f32).abs();
                    let oct_pen = if (d - 12.0).abs() < 0.5 { 0.06 } else { 0.0 };
                    jm + leap * (d - 5.0).max(0.0) + oct_pen
                };
                if score[j] - c > b.1 { b = (j, score[j] - c); }
            }
            next[i] = b.1 + gain;
            back[k][i] = b.0 as u16;
        }
        score = next;
    }
    let mut i = score.iter().enumerate().fold((0, f32::MIN), |a, (i, v)| if *v > a.1 { (i, *v) } else { a }).0;
    let mut o = vec![None; t];
    for k in (0..t).rev() {
        o[k] = if i == n { None } else { Some(lo + i as i32) };
        i = back[k][i] as usize;
    }
    o
}

fn beats(on: &[f32], rate: f64) -> (f64, Vec<usize>) {
    let m = on.iter().sum::<f32>() / on.len().max(1) as f32;
    let v: Vec<f32> = on.iter().map(|x| x - m).collect();
    let mut best = (f32::MIN, 30.0f64);
    let mut p = rate * 60.0 / 180.0;
    while p < rate * 60.0 / 80.0 {
        let mut s = 0.0;
        for h in 1..=8 {
            let d = p * h as f64;
            let (i, f) = (d as usize, d.fract() as f32);
            if i + 1 >= v.len() { break; }
            s += (0..v.len() - i - 1).map(|k| v[k] * (v[k + i] * (1.0 - f) + v[k + i + 1] * f)).sum::<f32>();
        }
        let o = (rate * 60.0 / p / 125.0).log2() as f32;
        let s = s * (-0.5 * o * o / 0.8).exp();
        if s > best.0 { best = (s, p); }
        p += 0.02;
    }
    let p = best.1;
    let z = high(on, 0.95);
    let n = on.len();
    let mut sc = vec![0f32; n];
    let mut bk = vec![usize::MAX; n];
    for k in 0..n {
        let mut b = (0f32, usize::MAX);
        for d in (p * 0.6) as usize..=(p * 1.6) as usize {
            if d == 0 || d > k { continue; }
            let q = sc[k - d] - 60.0 * ((d as f64 / p).ln() as f32).powi(2);
            if q > b.0 { b = (q, k - d); }
        }
        sc[k] = b.0 + (on[k] / z).min(1.0);
        bk[k] = b.1;
    }
    let tail = n.saturating_sub(p as usize + 1);
    let mut k = (tail..n).max_by(|a, b| sc[*a].partial_cmp(&sc[*b]).unwrap()).unwrap_or(0);
    let mut o = vec![k];
    while bk[k] != usize::MAX { k = bk[k]; o.push(k); }
    while k > p as usize { k -= p as usize; o.push(k); }
    o.reverse();
    (p, o)
}

fn cells(b: &[usize], n: usize) -> Vec<(usize, usize)> {
    let mut e = vec![0];
    for w in b.windows(2) { for j in 0..4 { e.push(w[0] + (w[1] - w[0]) * j / 4); } }
    e.push(*b.last().unwrap_or(&0));
    let d = (n / b.len().max(1) / 4).max(6);
    while *e.last().unwrap() + d < n { let x = e.last().unwrap() + d; e.push(x); }
    e.push(n);
    e.dedup();
    e.windows(2).map(|w| (w[0], w[1])).filter(|c| c.1 > c.0).collect()
}

fn high(v: &[f32], q: f32) -> f32 {
    let mut s: Vec<f32> = v.iter().copied().filter(|x| *x > 0.0).collect();
    if s.is_empty() { return 1.0; }
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    s[((s.len() - 1) as f32 * q) as usize].max(1e-6)
}

fn pulse(m: i32) -> u16 { (CPU / (16.0 * hz(m)) - 1.0).round().clamp(8.0, 2047.0) as u16 }
fn triangle(m: i32) -> u16 { (CPU / (32.0 * hz(m)) - 1.0).round().clamp(2.0, 2047.0) as u16 }

pub struct Song {
    pub regs: Vec<[u8; 10]>,
    pub lead: Vec<Option<i32>>,
    pub second: Vec<Option<i32>>,
    pub bass: Vec<Option<i32>>,
    pub noise: Vec<(u8, u8)>,
}

pub fn silent(n: usize) -> Vec<[u8; 10]> { vec![[0x30, 0, 0x30, 0, 0, 0x30, 0, 8, 8, 0x80]; n] }

pub fn write(st: &(Vec<f32>, Vec<f32>), frames: usize, rate: f64) -> Song {
    let s = &st.0;
    let mid = |k: usize| (k as f64 / rate * FS as f64) as usize;
    let n_stft = frames.div_ceil(2);
    let win_m = hann(WIN_MID);
    let win_b = hann(WIN_BASS);
    let win_f = hann(NFFT_FAST);

    let (mag_m, mag_s): (Vec<Vec<f32>>, Vec<Vec<f32>>) = spread(n_stft, |t| {
        let c = mid(t * 2);
        (spec_slice(s, c, &win_m, NFFT_MID, MID_BINS), spec_slice(&st.1, c, &win_m, NFFT_MID, MID_BINS))
    }).into_iter().unzip();

    let mag_b: Vec<Vec<f32>> = spread(n_stft, |t| spec_slice(s, mid(t * 2), &win_b, NFFT_BASS, BASS_BINS));

    let (harm_m, perc_m) = hpss(&mag_m, 3, 0.35);
    let (harm_b, perc_b) = hpss(&mag_b, 4, 0.45);

    let fast_specs: Vec<Vec<f32>> = spread(frames, |k| spec_slice(s, mid(k), &win_f, NFFT_FAST, NFFT_FAST / 2 + 1));
    let b_m0 = (240.0 * NFFT_FAST as f32 / FS as f32) as usize;
    let b_m1 = (3800.0 * NFFT_FAST as f32 / FS as f32) as usize;
    let b_lo1 = (125.0 * NFFT_FAST as f32 / FS as f32) as usize;
    let b_hi0 = (5000.0 * NFFT_FAST as f32 / FS as f32) as usize;
    let mut onset = vec![0.0f32; frames];
    let mut mid_flux = vec![0.0f32; frames];
    let mut lo_flux = vec![0.0f32; frames];
    let mut sn_flux = vec![0.0f32; frames];
    let mut hi_flux = vec![0.0f32; frames];
    let mut hi_energy = vec![0.0f32; frames];
    let mut lo_energy = vec![0.0f32; frames];
    let mut mid_perc_e = vec![0.0f32; frames];

    let mid_perc_ratio: Vec<f32> = (0..n_stft).map(|t| {
        let b0 = (220.0 * NFFT_MID as f32 / FS as f32) as usize;
        let b1 = (3500.0 * NFFT_MID as f32 / FS as f32) as usize;
        let pe: f32 = perc_m[t][b0..b1].iter().sum();
        let he: f32 = harm_m[t][b0..b1].iter().sum();
        pe / (pe + he + 1e-6)
    }).collect();

    let mid_perc_mag: Vec<f32> = (0..n_stft).map(|t| {
        let b0 = (220.0 * NFFT_MID as f32 / FS as f32) as usize;
        let b1 = (3500.0 * NFFT_MID as f32 / FS as f32) as usize;
        perc_m[t][b0..b1].iter().map(|x| x * x).sum::<f32>().sqrt()
    }).collect();

    let lo_perc_ratio: Vec<f32> = (0..n_stft).map(|t| {
        let b0 = (40.0 * NFFT_BASS as f32 / FS as f32) as usize;
        let b1 = (125.0 * NFFT_BASS as f32 / FS as f32) as usize;
        let pe: f32 = perc_b[t][b0..b1].iter().sum();
        let he: f32 = harm_b[t][b0..b1].iter().sum();
        pe / (pe + he + 1e-6)
    }).collect();

    let harm_flux_stft: Vec<f32> = (0..n_stft).map(|t| {
        if t == 0 { return 0.0; }
        let b0 = (240.0 * NFFT_MID as f32 / FS as f32) as usize;
        let b1 = (3500.0 * NFFT_MID as f32 / FS as f32) as usize;
        (b0..b1).map(|b| ((1.0 + 30.0 * harm_m[t][b]).ln() - (1.0 + 30.0 * harm_m[t - 1][b]).ln()).max(0.0)).sum()
    }).collect();

    for k in 0..frames {
        let mut he = 0.0f32;
        for b in b_hi0..fast_specs[k].len() { he += fast_specs[k][b] * fast_specs[k][b]; }
        hi_energy[k] = he.sqrt();
        let mut le = 0.0f32;
        for b in 2..=b_lo1 { le += fast_specs[k][b] * fast_specs[k][b]; }
        lo_energy[k] = le.sqrt();
        let ts = (k / 2).min(n_stft - 1);
        mid_perc_e[k] = mid_perc_mag[ts];
        if k < 2 { continue; }
        let mut all = 0.0f32;
        let mut mf = 0.0f32;
        let mut lf = 0.0f32;
        let mut hf = 0.0f32;
        for b in 2..fast_specs[k].len() {
            let d = ((1.0 + 30.0 * fast_specs[k][b]).ln() - (1.0 + 30.0 * fast_specs[k - 2][b]).ln()).max(0.0);
            all += d;
            if b <= b_lo1 { lf += d; }
            if b >= b_m0 && b <= b_m1 { mf += d; }
            if b >= b_hi0 { hf += d; }
        }
        onset[k] = all;
        mid_flux[k] = mf;
        lo_flux[k] = lf * (0.35 + 0.65 * lo_perc_ratio[ts]);
        sn_flux[k] = mf * mid_perc_ratio[ts].powf(1.5);
        hi_flux[k] = hf;
    }

    let (period, bt) = beats(&onset, rate);
    let grid = cells(&bt, frames);
    let ng = grid.len();

    let tilt_mid: Vec<f32> = (0..MID_BINS).map(|b| {
        let f = b as f32 * FS as f32 / NFFT_MID as f32;
        (f / 390.0).clamp(0.45, 2.00).powf(0.24)
    }).collect();

    let (lead_sal_f, bass_sal_f): (Vec<Vec<f32>>, Vec<Vec<f32>>) = spread(n_stft, |t| {
        let cen: Vec<f32> = harm_m[t].iter().zip(&mag_m[t]).zip(&mag_s[t]).map(|((&h, &m), &si)| {
            let w = m * m / (m * m + 2.2 * si * si + 1e-12);
            h * (0.23 + 0.77 * w)
        }).collect();
        let pk_cen = sharpen_peaks(&cen, &perc_m[t], Some(&tilt_mid), 0.42);
        let pk_bass = sharpen_peaks(&harm_b[t], &perc_b[t], None, 0.38);
        (lead_salience(&pk_cen, 52, 88), bass_salience(&pk_bass))
    }).into_iter().unzip();

    let keys = local_keys(&lead_sal_f, &bass_sal_f, &bt, &grid);

    let hf_norm = high(&harm_flux_stft, 0.92);
    let mf_norm = high(&mid_flux, 0.92);
    let on_norm = high(&onset, 0.92);
    let cell_flux: Vec<f32> = grid.iter().map(|&(a, _)| {
        let lo = a.saturating_sub(1);
        let hi = (a + 3).min(frames);
        mid_flux[lo..hi].iter().copied().fold(0.0f32, f32::max) / mf_norm
    }).collect();
    let lead_on_mod: Vec<f32> = grid.iter().map(|&(a, _)| {
        let s0 = (a / 2).min(n_stft - 1);
        let s1 = (s0 + 1).min(n_stft);
        let f = harm_flux_stft[s0..s1].iter().copied().fold(0.0f32, f32::max) / hf_norm;
        (1.24 - 0.56 * f.min(1.0)).clamp(0.68, 1.25)
    }).collect();
    let bass_on_mod: Vec<f32> = grid.iter().map(|&(a, _)| {
        let lo = a.saturating_sub(1);
        let hi = (a + 3).min(frames);
        let f = onset[lo..hi].iter().copied().fold(0.0f32, f32::max) / on_norm;
        (1.25 - 0.50 * f.min(1.0)).clamp(0.75, 1.25)
    }).collect();

    let gather_band = |sal_f: &[Vec<f32>], lo: i32, hi: i32, local_mix: f32, floor_frac: f32| -> (Vec<Vec<f32>>, Vec<f32>) {
        let mut raw: Vec<Vec<f32>> = grid.iter().map(|&(a, b)| {
            let s0 = (a / 2).min(n_stft - 1);
            let s1 = (b.div_ceil(2)).min(n_stft).max(s0 + 1);
            let mut v = vec![0.0f32; NOTES];
            for i in (lo - LOW) as usize..(hi - LOW) as usize {
                let sum: f32 = (s0..s1).map(|t| sal_f[t][i]).sum();
                v[i] = sum / (s1 - s0) as f32;
            }
            v
        }).collect();
        let peaks: Vec<f32> = raw.iter().map(|v| v[(lo - LOW) as usize..(hi - LOW) as usize].iter().copied().fold(0.0, f32::max)).collect();
        let g_norm = high(&peaks, 0.90);
        let mut loc_norm = vec![g_norm; ng];
        for g in 0..ng {
            let a = g.saturating_sub(14);
            let b = (g + 14).min(ng - 1);
            let mut mx = 0.0f32;
            for j in a..=b { if peaks[j] > mx { mx = peaks[j]; } }
            loc_norm[g] = (local_mix * mx + (1.0 - local_mix) * g_norm).max(g_norm * floor_frac);
        }
        for (g, v) in raw.iter_mut().enumerate() {
            let (root, is_min) = keys[g];
            let d = loc_norm[g];
            for i in (lo - LOW) as usize..(hi - LOW) as usize {
                let x = (v[i] / d).min(1.5);
                v[i] = x * key_weight(LOW + i as i32, root, is_min);
            }
        }
        (raw, peaks)
    };

    let (bass_grid, _) = gather_band(&bass_sal_f, 31, 55, 0.45, 0.25);
    let (mut lead_grid, lead_peaks) = gather_band(&lead_sal_f, 58, 86, 0.45, 0.25);

    let g_lead_floor = high(&lead_peaks, 0.90) * 0.22;
    for (g, v) in lead_grid.iter_mut().enumerate() {
        let mut att = if lead_peaks[g] < g_lead_floor { (lead_peaks[g] / g_lead_floor).powi(2) } else { 1.0 };
        let mean: f32 = v[(58 - LOW) as usize..(86 - LOW) as usize].iter().sum::<f32>() / 28.0;
        let pk = v[(58 - LOW) as usize..(86 - LOW) as usize].iter().copied().fold(0.0f32, f32::max);
        let dom = ((pk / (mean + 1e-6) - 1.3) / 1.5).clamp(0.58, 1.0);
        att *= dom;
        for x in v.iter_mut() { *x *= att; }
    }

    let mut key_counts = [0usize; 24];
    for &(r, m) in &keys { key_counts[r + if m { 12 } else { 0 }] += 1; }
    let dom_k = key_counts.iter().enumerate().max_by_key(|x| x.1).unwrap().0;
    let key_changes = keys.windows(2).filter(|w| w[0] != w[1]).count();
    println!("beat {:.1} per minute, key {}{} (changes {})", rate * 60.0 / period, dom_k % 12, if dom_k >= 12 { "m" } else { "" }, key_changes);

    let bass_g = track(&bass_grid, 31, 55, 0.16, 0.22, 0.014, 39.0, 0.010, &bass_on_mod);
    let lead_g = track(&lead_grid, 58, 86, 0.33, 0.18, 0.014, 69.0, 0.012, &lead_on_mod);

    let open = |t: &[Option<i32>]| -> Vec<Option<i32>> {
        let mut o = vec![None; frames];
        for (&(a, b), &v) in grid.iter().zip(t) { o[a..b].fill(v); }
        o
    };
    let bass = open(&bass_g);
    let mut lead = open(&lead_g);

    let sec_sal_f: Vec<Vec<f32>> = spread(n_stft, |t| {
        let f = (t * 2).min(frames - 1);
        let mut res = harm_m[t].clone();
        if let Some(l) = lead[f] { notch_harmonics(&mut res, NFFT_MID, l, 5, 0.20); }
        if let Some(b) = bass[f] { notch_harmonics(&mut res, NFFT_MID, b, 2, 0.45); }
        let pk_res = sharpen_peaks(&res, &perc_m[t], None, 0.42);
        lead_salience(&pk_res, 48, 84)
    });

    let (mut sec_grid, _) = gather_band(&sec_sal_f, 48, 84, 0.50, 0.25);
    for (g, l) in lead_g.iter().enumerate() {
        if let Some(l) = l {
            for m in 48..84 {
                let idx = (m - LOW) as usize;
                let diff = (m - l).abs();
                if diff <= 1 || diff == 11 || diff == 12 {
                    sec_grid[g][idx] = 0.0;
                } else {
                    let iv = (m - l).rem_euclid(12);
                    let cons = match iv {
                        3 | 4 | 5 | 7 | 8 | 9 => 1.15,
                        2 | 10 => 0.85,
                        _ => 0.72,
                    };
                    sec_grid[g][idx] *= cons;
                }
            }
        }
    }
    let second_g = track(&sec_grid, 48, 84, 0.37, 0.22, 0.014, 62.0, 0.010, &lead_on_mod);
    let second = open(&second_g);

    let mut note_start = 0usize;
    for g in 1..ng {
        let a = grid[g].0;
        if lead_g[g] != lead_g[g - 1] {
            note_start = a;
            continue;
        }
        if let Some(m) = lead_g[g] {
            if grid[g].1 - a >= 5 && a >= note_start + 11 {
                let s_pre = (a.saturating_sub(4) / 2).min(n_stft - 1);
                let s_at = (a / 2).min(n_stft - 1);
                let s_post = ((a + 4) / 2).min(n_stft - 1);
                let idx = (m - LOW) as usize;
                let v_pre = lead_sal_f[s_pre][idx];
                let v_at = lead_sal_f[s_at][idx];
                let v_post = lead_sal_f[s_post][idx];
                let trough = v_at < v_pre * 0.76 && v_at < v_post * 0.72;
                let sharp_rise = v_post > v_pre * 1.45 && cell_flux[g] > 0.35;
                if trough || sharp_rise {
                    if a > 0 { lead[a - 1] = None; }
                    note_start = a;
                }
            }
        }
    }

    let level = |sal_f: &[Vec<f32>], t: &[Option<i32>]| -> Vec<f32> {
        let v: Vec<f32> = t.iter().enumerate().map(|(k, n)| n.map_or(0.0, |n| sal_f[(k / 2).min(n_stft - 1)][(n - LOW) as usize])).collect();
        let z = high(&v, 0.90);
        let mut e = 0.0f32;
        v.into_iter().map(|x| { let x = (x / z).min(1.0); e = x.max(e * 0.92); e }).collect()
    };
    let (ll, sl) = (level(&lead_sal_f, &lead), level(&sec_sal_f, &second));

    let rise = |v: &[f32], win: usize| -> Vec<f32> {
        (0..v.len()).map(|k| {
            let f = v[k.saturating_sub(win)..=k].iter().copied().fold(f32::MAX, f32::min);
            (v[k] - f).max(0.0)
        }).collect()
    };
    let hr = rise(&hi_energy, 10);
    let (hz_, hfz_, kz_, sz_) = (high(&hr, 0.96), high(&hi_flux, 0.96), high(&lo_flux, 0.96), high(&sn_flux, 0.96));
    let hi_floor = high(&hi_energy, 0.90) * 0.18;
    let lo_floor = high(&lo_energy, 0.90) * 0.22;
    let sn_floor = high(&mid_perc_e, 0.90) * 0.30;
    let mut noise = vec![(0u8, 2u8); frames];
    let mut kick_t = 0u8;
    let mut kick_v = 0.0f32;
    let mut snare_t = 0u8;
    let mut snare_v = 0.0f32;
    let mut last_k = 0usize;
    let mut last_s = 0usize;
    for k in 0..frames {
        let ts = (k / 2).min(n_stft - 1);
        let l = if lo_energy[k] > lo_floor { (lo_flux[k] / kz_).min(1.4) } else { 0.0 };
        let sn = if mid_perc_e[k] > sn_floor && mid_perc_ratio[ts] > 0.34 { (sn_flux[k] / sz_).min(1.4) } else { 0.0 };
        let h_raw = (0.65 * (hr[k] / hz_) + 0.35 * (hi_flux[k] / hfz_)).min(1.0);
        let h = if hi_energy[k] < hi_floor { h_raw * (hi_energy[k] / hi_floor).powi(2) } else { h_raw };
        let k_pk = k > 0 && k + 1 < frames && lo_flux[k] >= lo_flux[k - 1] && lo_flux[k] >= lo_flux[k + 1];
        let s_pk = k > 0 && k + 1 < frames && sn_flux[k] >= sn_flux[k - 1] && sn_flux[k] >= sn_flux[k + 1];
        let k_loc = lo_flux[k.saturating_sub(14)..=(k + 14).min(frames - 1)].iter().sum::<f32>() / 29.0;
        let s_loc = sn_flux[k.saturating_sub(14)..=(k + 14).min(frames - 1)].iter().sum::<f32>() / 29.0;
        if k_pk && l > 0.42 && lo_flux[k] > k_loc * 1.75 && k >= last_k + 12 {
            kick_t = 3;
            kick_v = l.min(1.0);
            last_k = k;
        }
        if s_pk && sn > 0.55 && sn_flux[k] > s_loc * 2.10 && k >= last_s + 12 {
            snare_t = 3;
            snare_v = sn.min(1.0);
            last_s = k;
        }
        if kick_t > 0 && (snare_t == 0 || kick_t == 3) {
            let v = ((3.0 + kick_t as f32 * 3.0) * (0.55 + 0.45 * kick_v)).round().clamp(2.0, 14.0) as u8;
            noise[k] = (v, 13);
            kick_t -= 1;
            if snare_t > 0 { snare_t -= 1; }
        } else if snare_t > 0 {
            let v = ((2.0 + snare_t as f32 * 2.8) * (0.55 + 0.45 * snare_v)).round().clamp(2.0, 11.0) as u8;
            let per = if snare_t >= 2 { 6 } else { 8 };
            noise[k] = (v, per);
            snare_t -= 1;
            if kick_t > 0 { kick_t -= 1; }
        } else if h > 0.20 {
            let v = (((h - 0.12) / 0.88).powf(0.8) * 9.0).round().clamp(1.0, 9.0) as u8;
            noise[k] = (v, if h > 0.72 { 4 } else { 2 });
        }
    }

    let mut regs = silent(frames);
    let mut lead_age = 0usize;
    let mut sec_age = 0usize;
    for k in 0..frames {
        let r = &mut regs[k];
        let vol = |x: f32, top: f32| (x.powf(0.6) * top).round().clamp(2.0, 15.0) as u8;
        if let Some(n) = lead[k] {
            if k == 0 || lead[k - 1] != lead[k] { lead_age = 0; } else { lead_age += 1; }
            let p = pulse(n);
            let boost = if lead_age == 0 { 3 } else if lead_age == 1 { 2 } else if lead_age == 2 { 1 } else { 0 };
            r[0] = 0x40 | 0x30 | (vol(ll[k], 12.0) + boost).min(15);
            r[1] = p as u8;
            r[7] = 8 | (p >> 8) as u8;
        }
        if let Some(n) = second[k] {
            if k == 0 || second[k - 1] != second[k] { sec_age = 0; } else { sec_age += 1; }
            let p = pulse(n);
            let boost = if sec_age == 0 { 2 } else { 0 };
            r[2] = 0x80 | 0x30 | (vol(sl[k], 7.0) + boost).min(15);
            r[3] = p as u8;
            r[8] = 8 | (p >> 8) as u8;
        }
        if let Some(n) = bass[k] { let p = triangle(n); r[4] = p as u8; r[9] = 0xF8 | (p >> 8) as u8; } else if k > 0 { r[4] = regs_low(&bass, k); }
        r[5] = 0x30 | noise[k].0;
        r[6] = noise[k].1;
    }
    let mut last = [8u8, 8, 0];
    for r in regs.iter_mut() {
        if r[0] & 15 == 0 { r[7] = last[0]; } else { last[0] = r[7]; }
        if r[2] & 15 == 0 { r[8] = last[1]; } else { last[1] = r[8]; }
    }
    Song { regs, lead, second, bass, noise }
}

fn regs_low(b: &[Option<i32>], k: usize) -> u8 { b[..k].iter().rev().flatten().next().map_or(0, |n| triangle(*n) as u8) }

pub fn play(regs: &[[u8; 10]], rate: f64) -> Vec<f32> {
    let fs = 44100.0;
    let n = (regs.len() as f64 / rate * fs) as usize;
    let mut o = vec![0f32; n];
    let mut ph = [0f64; 4];
    let mut lfsr = 1u16;
    let per = [4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068];
    for (i, o) in o.iter_mut().enumerate() {
        let r = &regs[((i as f64 / fs * rate) as usize).min(regs.len() - 1)];
        let mut p = 0.0;
        for (c, (v, a, h)) in [(0, 1, 7), (2, 3, 8)].into_iter().enumerate() {
            let t = r[a] as f64 + ((r[h] & 7) as f64) * 256.0;
            ph[c] = (ph[c] + CPU / (16.0 * (t + 1.0)) / fs).fract();
            let d = [0.125, 0.25, 0.5, 0.75][(r[v] >> 6) as usize];
            if ph[c] < d && t >= 8.0 { p += (r[v] & 15) as f64; }
        }
        let mut t = 7.5;
        if r[9] & 0x7F != 0 {
            let q = r[4] as f64 + ((r[9] & 7) as f64) * 256.0;
            ph[2] = (ph[2] + CPU / (32.0 * (q + 1.0)) / fs).fract();
            t = ((ph[2] * 32.0) as i32 - 16).abs() as f64;
        }
        ph[3] += CPU / per[(r[6] & 15) as usize] as f64 / fs;
        while ph[3] >= 1.0 { ph[3] -= 1.0; let b = (lfsr ^ lfsr >> 1) & 1; lfsr = lfsr >> 1 | b << 14; }
        let z = if lfsr & 1 == 0 { (r[5] & 15) as f64 } else { 0.0 };
        let a = if p > 0.0 { 95.88 / (8128.0 / p + 100.0) } else { 0.0 };
        let b = 159.79 / (1.0 / (t / 8227.0 + z / 12241.0 + 1e-9) + 100.0);
        *o = (a + b) as f32;
    }
    let (mut x0, mut y0) = (0.0, 0.0);
    for v in o.iter_mut() { let y = *v - x0 + 0.996 * y0; x0 = *v; y0 = y; *v = y * 1.6; }
    o
}
