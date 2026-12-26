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
const WIN_BASS: usize = 3072;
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
        let e1_m = e1_arr[idx];
        let e1_sub = e1_arr[sub_idx];
        let mut val = s_m;
        if m >= 79 {
            if e1_sub > 0.08 * e1_m && odd_sub > 0.12 * e1_m {
                let r = odd_sub / (e1_m + 1e-6);
                val /= 1.0 + 3.8 * r;
            }
            if m - 19 >= lo {
                let f_idx = (m - 19 - LOW) as usize;
                let ex_fifth = (odd_arr[f_idx] - 0.32 * e1_m).max(0.0) * 0.50;
                val = (val - ex_fifth).max(0.0);
            }
        } else if e1_sub > 0.34 * e1_m && odd_sub > 0.32 * e1_m {
            let r = (odd_sub / (e1_m + 1e-6) - 0.28).max(0.0);
            val /= 1.0 + 1.4 * r;
        }
        out[idx] = val.max(0.0);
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

fn pool_repeats(lead_grid: &mut [Vec<f32>], bass_grid: &mut [Vec<f32>]) {
    let ng = lead_grid.len();
    let nu = ng / 2;
    if nu < 80 { return; }
    let l0 = (58 - LOW) as usize;
    let l_len = 28usize;
    let b0 = (31 - LOW) as usize;
    let b_len = 24usize;

    let mut lv = vec![[0.0f32; 28]; nu];
    let mut lc = vec![[0.0f32; 12]; nu];
    let mut l_act = vec![false; nu];
    let mut bc = vec![[0.0f32; 12]; nu];
    for u in 0..nu {
        let mut raw_l = [0.0f32; 28];
        let mut mx = 0.0f32;
        for j in 0..l_len {
            let v = 0.5 * (lead_grid[u * 2][l0 + j] + lead_grid[u * 2 + 1][l0 + j]);
            raw_l[j] = v;
            if v > mx { mx = v; }
        }
        if mx > 0.36 {
            l_act[u] = true;
            let mut norm = 0.0f32;
            let mut raw_lc = [0.0f32; 12];
            for j in 0..l_len {
                let s = (raw_l[j] / mx).powi(3);
                lv[u][j] = s;
                norm += s * s;
                let pc = ((58 + j as i32).rem_euclid(12)) as usize;
                if s > raw_lc[pc] { raw_lc[pc] = s; }
            }
            norm = norm.sqrt().max(1e-6);
            for j in 0..l_len { lv[u][j] /= norm; }
            let lcn = raw_lc.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
            for c in 0..12 { lc[u][c] = raw_lc[c] / lcn; }
        }
        let mut raw_b = [0.0f32; 12];
        let mut bmx = 0.0f32;
        for j in 0..b_len {
            let v = 0.5 * (bass_grid[u * 2][b0 + j] + bass_grid[u * 2 + 1][b0 + j]);
            let pc = ((31 + j as i32).rem_euclid(12)) as usize;
            if v > raw_b[pc] { raw_b[pc] = v; }
            if v > bmx { bmx = v; }
        }
        if bmx > 0.15 {
            let mut bn = 0.0f32;
            for c in 0..12 {
                let s = (raw_b[c] / bmx).powi(4);
                bc[u][c] = s;
                bn += s * s;
            }
            bn = bn.sqrt().max(1e-6);
            for c in 0..12 { bc[u][c] /= bn; }
        }
    }

    let min_lag = 48usize;
    let max_lag = nu.saturating_sub(32);
    if max_lag <= min_lag { return; }

    let mut pairs: Vec<(usize, i32)> = Vec::new();
    for lag in min_lag..max_lag {
        for shift in -5i32..=6 {
            pairs.push((lag, shift));
        }
    }

    let raw_segs: Vec<Vec<(usize, usize, usize, i32, f32)>> = spread(pairs.len(), |pi| {
        let (lag, shift) = pairs[pi];
        let dt = shift.rem_euclid(12) as usize;
        let len = nu - lag;
        let mut sim = vec![0.0f32; len];
        let mut lsim = vec![0.0f32; len];
        for u in 0..len {
            let mut bd = 0.0f32;
            for c in 0..12 { bd += bc[u][c] * bc[u + lag][(c + dt) % 12]; }
            if l_act[u] && l_act[u + lag] {
                let mut ld = 0.0f32;
                for j in 0..l_len {
                    let jj = j as i32 + shift;
                    if jj >= 0 && (jj as usize) < l_len {
                        ld += lv[u][j] * lv[u + lag][jj as usize];
                    }
                }
                let mut cd = 0.0f32;
                for c in 0..12 { cd += lc[u][c] * lc[u + lag][(c + dt) % 12]; }
                let lm = 0.72 * ld + 0.28 * cd;
                lsim[u] = lm;
                sim[u] = 0.78 * lm + 0.22 * bd;
            } else if !l_act[u] && !l_act[u + lag] {
                sim[u] = 0.35 + 0.25 * bd;
            } else {
                sim[u] = 0.08 * bd;
            }
        }
        let w = 16usize;
        if len < 32 { return vec![]; }
        let mut pref = vec![0.0f32; len + 1];
        for u in 0..len { pref[u + 1] = pref[u] + sim[u]; }
        let mut sm = vec![0.0f32; len];
        for u in 0..len {
            let a = u.saturating_sub(w / 2);
            let b = (u + w / 2 + 1).min(len);
            sm[u] = (pref[b] - pref[a]) / (b - a) as f32;
        }
        let mut segs = Vec::new();
        let mut u = 0usize;
        let sm_hi = if shift == 0 { 0.56 } else { 0.54 };
        let sm_lo = if shift == 0 { 0.50 } else { 0.48 };
        let min_l = if shift == 0 { 0.54 } else { 0.51 };
        let min_len = if shift == 0 { 32 } else { 28 };
        while u < len {
            if sm[u] >= sm_hi {
                let s0 = u;
                while u < len && sm[u] >= sm_lo { u += 1; }
                let s1 = u;
                if s1 - s0 >= min_len {
                    let mut act_cnt = 0usize;
                    let mut act_sum = 0.0f32;
                    let mut tot_sum = 0.0f32;
                    for k in s0..s1 {
                        tot_sum += sim[k];
                        if l_act[k] && l_act[k + lag] {
                            act_cnt += 1;
                            act_sum += lsim[k];
                        }
                    }
                    let mean_l = if act_cnt > 0 { act_sum / act_cnt as f32 } else { 0.0 };
                    let mean_t = tot_sum / (s1 - s0) as f32;
                    if act_cnt >= 14 && mean_l >= min_l && mean_t >= sm_hi {
                        segs.push((s0, s1, lag, shift, mean_t * ((s1 - s0) as f32).sqrt()));
                    }
                }
            } else {
                u += 1;
            }
        }
        segs
    });

    let mut all_segs: Vec<(usize, usize, usize, i32, f32)> = raw_segs.into_iter().flatten().collect();
    all_segs.sort_by(|a, b| b.4.partial_cmp(&a.4).unwrap());

    let mut kept: Vec<(usize, usize, usize, i32, f32)> = Vec::new();
    let mut n_exact = 0usize;
    let mut n_trans = 0usize;
    for seg in all_segs {
        if seg.3 == 0 && n_exact >= 10 { continue; }
        if seg.3 != 0 && n_trans >= 3 { continue; }
        let dup = kept.iter().any(|k| {
            (k.2 as isize - seg.2 as isize).abs() <= 6
                && seg.0 < k.1 && k.0 < seg.1
        });
        if !dup {
            if seg.3 == 0 { n_exact += 1; } else { n_trans += 1; }
            kept.push(seg);
        }
    }

    let lead_orig = lead_grid.to_vec();
    let bass_orig = bass_grid.to_vec();
    let mut lead_acc = vec![vec![0.0f32; NOTES]; ng];
    let mut bass_acc = vec![vec![0.0f32; NOTES]; ng];
    let mut wl_acc = vec![0.0f32; ng];
    let mut wb_acc = vec![0.0f32; ng];

    let mut trans_cnt = 0usize;
    for &(u0, u1, lag_u, shift, _) in &kept {
        let g0 = u0 * 2;
        let g1 = (u1 * 2).min(ng);
        let mut best_lag = lag_u * 2;
        let mut best_sc = f32::MIN;
        let base_lag = lag_u * 2;
        for d in -2isize..=2 {
            let lg = (base_lag as isize + d).max(1) as usize;
            if g1 + lg > ng { continue; }
            let mut sc = 0.0f32;
            for g in g0..g1 {
                let ma = lead_orig[g][l0..l0 + l_len].iter().copied().fold(0.0f32, f32::max);
                let mb = lead_orig[g + lg][l0..l0 + l_len].iter().copied().fold(0.0f32, f32::max);
                if ma < 0.30 || mb < 0.30 { continue; }
                for j in 0..l_len {
                    let jj = j as i32 + shift;
                    if jj >= 0 && (jj as usize) < l_len {
                        let va = (lead_orig[g][l0 + j] / ma).powi(3);
                        let vb = (lead_orig[g + lg][l0 + jj as usize] / mb).powi(3);
                        sc += va * vb;
                    }
                }
            }
            if sc > best_sc { best_sc = sc; best_lag = lg; }
        }
        if g1 + best_lag > ng { continue; }
        if shift != 0 { trans_cnt += 1; }

        let slen = g1 - g0;
        let mut gsim = vec![0.0f32; slen];
        for i in 0..slen {
            let ga = g0 + i;
            let gb = ga + best_lag;
            let ma = lead_orig[ga][l0..l0 + l_len].iter().copied().fold(0.0f32, f32::max);
            let mb = lead_orig[gb][l0..l0 + l_len].iter().copied().fold(0.0f32, f32::max);
            if ma < 0.32 && mb < 0.32 {
                gsim[i] = 0.70;
                continue;
            }
            if ma < 0.32 || mb < 0.32 {
                gsim[i] = 0.0;
                continue;
            }
            let (mut dot, mut na, mut nb) = (0.0f32, 0.0f32, 0.0f32);
            for j in 0..l_len {
                let va = (lead_orig[ga][l0 + j] / ma).powi(3);
                na += va * va;
                let jj = j as i32 + shift;
                if jj >= 0 && (jj as usize) < l_len {
                    let vb = (lead_orig[gb][l0 + jj as usize] / mb).powi(3);
                    dot += va * vb;
                }
            }
            for j in 0..l_len {
                let vb = (lead_orig[gb][l0 + j] / mb).powi(3);
                nb += vb * vb;
            }
            gsim[i] = dot / (na * nb).sqrt().max(1e-6);
        }

        for i in 0..slen {
            let a = i.saturating_sub(6);
            let b = (i + 7).min(slen);
            let loc: f32 = gsim[a..b].iter().sum::<f32>() / (b - a) as f32;
            let w = ((loc - 0.42) / 0.40).clamp(0.0, 1.0) * 0.45;
            if w <= 0.01 { continue; }
            let ga = g0 + i;
            let gb = ga + best_lag;
            let ma = lead_orig[ga][l0..l0 + l_len].iter().copied().fold(0.0f32, f32::max);
            let mb = lead_orig[gb][l0..l0 + l_len].iter().copied().fold(0.0f32, f32::max);
            if ma > 0.25 && mb > 0.25 {
                if wl_acc[ga] < 0.90 {
                    let wa = w.min(0.90 - wl_acc[ga]);
                    wl_acc[ga] += wa;
                    let scale = ma / mb;
                    for j in 0..l_len {
                        let jj = j as i32 + shift;
                        if jj >= 0 && (jj as usize) < l_len {
                            lead_acc[ga][l0 + j] += wa * lead_orig[gb][l0 + jj as usize] * (0.30 + 0.70 * scale);
                        }
                    }
                }
                if wl_acc[gb] < 0.90 {
                    let wb = w.min(0.90 - wl_acc[gb]);
                    wl_acc[gb] += wb;
                    let scale = mb / ma;
                    for j in 0..l_len {
                        let jj = j as i32 + shift;
                        if jj >= 0 && (jj as usize) < l_len {
                            lead_acc[gb][l0 + jj as usize] += wb * lead_orig[ga][l0 + j] * (0.30 + 0.70 * scale);
                        }
                    }
                }
            }
            let w_b = w * 0.65;
            if wb_acc[ga] < 0.65 {
                let wa = w_b.min(0.65 - wb_acc[ga]);
                wb_acc[ga] += wa;
                for j in 0..b_len {
                    let mut jj = j as i32 + shift;
                    if jj < 0 { jj += 12; }
                    if jj >= b_len as i32 { jj -= 12; }
                    if jj >= 0 && (jj as usize) < b_len {
                        bass_acc[ga][b0 + j] += wa * bass_orig[gb][b0 + jj as usize];
                    }
                }
            }
            if wb_acc[gb] < 0.65 {
                let wb = w_b.min(0.65 - wb_acc[gb]);
                wb_acc[gb] += wb;
                for j in 0..b_len {
                    let mut jj = j as i32 + shift;
                    if jj < 0 { jj += 12; }
                    if jj >= b_len as i32 { jj -= 12; }
                    if jj >= 0 && (jj as usize) < b_len {
                        bass_acc[gb][b0 + jj as usize] += wb * bass_orig[ga][b0 + j];
                    }
                }
            }
        }
    }

    for g in 0..ng {
        if wl_acc[g] > 0.0 {
            let d = 1.0 + wl_acc[g];
            for j in 0..l_len {
                lead_grid[g][l0 + j] = (lead_orig[g][l0 + j] + lead_acc[g][l0 + j]) / d;
            }
        }
        if wb_acc[g] > 0.0 {
            let d = 1.0 + wb_acc[g];
            for j in 0..b_len {
                bass_grid[g][b0 + j] = (bass_orig[g][b0 + j] + bass_acc[g][b0 + j]) / d;
            }
        }
    }
    println!("repeats found {} (transposed {})", kept.len(), trans_cnt);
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

fn quant(v: &[f32], q: f32) -> f32 {
    if v.is_empty() { return 0.0; }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    s[((s.len() - 1) as f32 * q) as usize]
}

fn pulse(m: i32) -> u16 { (CPU / (16.0 * hz(m)) - 1.0).round().clamp(8.0, 2047.0) as u16 }
fn triangle(m: i32) -> u16 { (CPU / (32.0 * hz(m)) - 1.0).round().clamp(2.0, 2047.0) as u16 }

fn refined_peak_f(spec: &[f32], nfft: usize, freq: f32, tol_semi: f32) -> Option<(f32, f32)> {
    let f_lo = freq * 2.0f32.powf(-tol_semi / 12.0);
    let f_hi = freq * 2.0f32.powf(tol_semi / 12.0);
    let b_lo = ((f_lo * nfft as f32 / FS as f32).floor() as usize).clamp(2, spec.len().saturating_sub(3));
    let b_hi = ((f_hi * nfft as f32 / FS as f32).ceil() as usize).clamp(b_lo, spec.len().saturating_sub(3));
    let mut best_b = b_lo;
    let mut best_v = spec[b_lo];
    for b in (b_lo + 1)..=b_hi {
        if spec[b] > best_v { best_v = spec[b]; best_b = b; }
    }
    if best_v < 1e-6 { return None; }
    let a = (spec[best_b - 1] + 1e-9).ln();
    let c = (spec[best_b] + 1e-9).ln();
    let d = (spec[best_b + 1] + 1e-9).ln();
    let denom = a - 2.0 * c + d;
    let delta = if denom.abs() > 1e-7 && c >= a && c >= d {
        (0.5 * (a - d) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    Some(((best_b as f32 + delta) * FS as f32 / nfft as f32, best_v))
}

fn measure_f0_cents(spec: &[f32], nfft: usize, midi: i32) -> Option<f32> {
    let f_nom = hz(midi) as f32;
    let mut fsum = 0.0f32;
    let mut wsum = 0.0f32;
    for h in 1..=4 {
        let fh = f_nom * h as f32;
        if fh > 7500.0 { break; }
        if let Some((fp, amp)) = refined_peak_f(spec, nfft, fh, 0.72) {
            let b_c = ((fh * nfft as f32 / FS as f32).round() as usize).clamp(1, spec.len() - 1);
            let lo = b_c.saturating_sub(12).max(1);
            let hi = (b_c + 12).min(spec.len() - 1);
            let bg = quant(&spec[lo..=hi], 0.5);
            let prom = (amp - 1.15 * bg).max(0.0);
            if prom > bg * 0.35 {
                let w = prom * (h as f32).powf(0.25);
                fsum += w * (fp / h as f32);
                wsum += w;
            }
        }
    }
    if wsum > 1e-6 {
        let f_est = fsum / wsum;
        Some(1200.0 * (f_est / f_nom).log2())
    } else {
        None
    }
}

fn note_amp(spec: &[f32], nfft: usize, midi: i32) -> f32 {
    let f0 = hz(midi) as f32;
    let w = [1.0f32, 0.70, 0.50, 0.35];
    let mut e = 0.0f32;
    for h in 0..4 {
        let fh = f0 * (h + 1) as f32;
        if fh > 7500.0 { break; }
        e += w[h] * peak_at(spec, nfft, fh, 0.45);
    }
    e
}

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
    let (harm_s, _) = hpss(&mag_s, 3, 0.35);
    let (harm_b, perc_b) = hpss(&mag_b, 4, 0.28);

    let fast_specs: Vec<Vec<f32>> = spread(frames, |k| spec_slice(s, mid(k), &win_f, NFFT_FAST, NFFT_FAST / 2 + 1));
    let b_m0 = (240.0 * NFFT_FAST as f32 / FS as f32) as usize;
    let b_m1 = (3800.0 * NFFT_FAST as f32 / FS as f32) as usize;
    let b_sn1 = (2200.0 * NFFT_FAST as f32 / FS as f32) as usize;
    let b_lo1 = (135.0 * NFFT_FAST as f32 / FS as f32) as usize;
    let b_hi0 = (3500.0 * NFFT_FAST as f32 / FS as f32) as usize;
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

    let bass_flux_stft: Vec<f32> = (0..n_stft).map(|t| {
        if t == 0 { return 0.0; }
        let b0 = (45.0 * NFFT_BASS as f32 / FS as f32) as usize;
        let b1 = (260.0 * NFFT_BASS as f32 / FS as f32) as usize;
        (b0..b1).map(|b| ((1.0 + 40.0 * harm_b[t][b]).ln() - (1.0 + 40.0 * harm_b[t - 1][b]).ln()).max(0.0)).sum()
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
        let mut sf = 0.0f32;
        let mut lf = 0.0f32;
        let mut hf = 0.0f32;
        for b in 2..fast_specs[k].len() {
            let d = ((1.0 + 30.0 * fast_specs[k][b]).ln() - (1.0 + 30.0 * fast_specs[k - 2][b]).ln()).max(0.0);
            all += d;
            if b <= b_lo1 { lf += d; }
            if b >= b_m0 && b <= b_m1 { mf += d; }
            if b >= b_m0 && b <= b_sn1 { sf += d; }
            if b >= b_hi0 { hf += d; }
        }
        onset[k] = all;
        mid_flux[k] = mf;
        lo_flux[k] = lf * (0.35 + 0.65 * lo_perc_ratio[ts]);
        sn_flux[k] = sf * mid_perc_ratio[ts].powf(1.5);
        hi_flux[k] = hf;
    }

    let (period, bt) = beats(&onset, rate);
    let grid = cells(&bt, frames);
    let ng = grid.len();

    let tilt_mid: Vec<f32> = (0..MID_BINS).map(|b| {
        let f = b as f32 * FS as f32 / NFFT_MID as f32;
        (f / 390.0).clamp(0.45, 2.00).powf(0.24)
    }).collect();

    let b_v0 = (260.0 * NFFT_MID as f32 / FS as f32) as usize;
    let b_v1 = (3200.0 * NFFT_MID as f32 / FS as f32) as usize;
    let b_vh = (600.0 * NFFT_MID as f32 / FS as f32) as usize;
    let mut tot_m = 0.0f64;
    let mut tot_s = 0.0f64;
    for t in 0..n_stft {
        for b in b_v0..b_v1 {
            tot_m += (harm_m[t][b] as f64).powi(2);
            tot_s += (harm_s[t][b] as f64).powi(2);
        }
    }
    let stereo_amt = ((tot_s.sqrt() / (tot_m.sqrt() + 1e-12)) as f32).clamp(0.0, 1.0);
    let st_fac = (stereo_amt / 0.12).min(1.0);
    let s_wt = 4.2 * st_fac;

    let sal_pack: Vec<(Vec<f32>, Vec<f32>, f32, f32, Vec<f32>)> = spread(n_stft, |t| {
        let mut cen = vec![0.0f32; MID_BINS];
        let mut hm_e = 0.0f32;
        let mut hs_e = 0.0f32;
        let mut hi_c = 0.0f32;
        for b in 0..MID_BINS {
            let hm = harm_m[t][b];
            let hs = harm_s[t][b];
            let w = hm * hm / (hm * hm + s_wt * hs * hs + 1e-12);
            let sub = (hm - 0.85 * st_fac * hs).max(0.0);
            let c = 0.62 * hm * (0.10 + 0.90 * w) + 0.38 * sub;
            cen[b] = c;
            if b >= b_v0 && b < b_v1 {
                hm_e += hm * hm;
                hs_e += hs * hs;
                if b >= b_vh { hi_c += c * c; }
            }
        }
        let pk_cen = sharpen_peaks(&cen, &perc_m[t], Some(&tilt_mid), 0.42);
        let pk_bass = sharpen_peaks(&harm_b[t], &perc_b[t], None, 0.38);
        let ms = hm_e.sqrt() / (hs_e.sqrt() + 1e-6);
        (lead_salience(&pk_cen, 52, 88), bass_salience(&pk_bass), ms, hi_c.sqrt(), cen)
    });
    let mut lead_sal_f = Vec::with_capacity(n_stft);
    let mut bass_sal_f = Vec::with_capacity(n_stft);
    let mut band_ms = Vec::with_capacity(n_stft);
    let mut cen_hi = Vec::with_capacity(n_stft);
    let mut cen_specs = Vec::with_capacity(n_stft);
    for (ls, bs, ms, hc, cs) in sal_pack {
        lead_sal_f.push(ls);
        bass_sal_f.push(bs);
        band_ms.push(ms);
        cen_hi.push(hc);
        cen_specs.push(cs);
    }

    let keys = local_keys(&lead_sal_f, &bass_sal_f, &bt, &grid);

    let hf_norm = high(&harm_flux_stft, 0.92);
    let bf_norm = high(&bass_flux_stft, 0.92);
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
        let fo = onset[lo..hi].iter().copied().fold(0.0f32, f32::max) / on_norm;
        let s0 = (a / 2).min(n_stft - 1);
        let s1 = (s0 + 2).min(n_stft);
        let fb = bass_flux_stft[s0..s1].iter().copied().fold(0.0f32, f32::max) / bf_norm;
        let f = (0.35 * fo + 0.65 * fb).min(1.2);
        (1.26 - 0.62 * f).clamp(0.56, 1.26)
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

    let (mut bass_grid, _) = gather_band(&bass_sal_f, 31, 55, 0.45, 0.25);
    let (mut lead_grid, lead_peaks) = gather_band(&lead_sal_f, 58, 86, 0.62, 0.20);

    let cell_ms: Vec<f32> = grid.iter().map(|&(a, b)| {
        let s0 = (a / 2).min(n_stft - 1);
        let s1 = (b.div_ceil(2)).min(n_stft).max(s0 + 1);
        band_ms[s0..s1].iter().sum::<f32>() / (s1 - s0) as f32
    }).collect();
    let cell_hi: Vec<f32> = grid.iter().map(|&(a, b)| {
        let s0 = (a / 2).min(n_stft - 1);
        let s1 = (b.div_ceil(2)).min(n_stft).max(s0 + 1);
        cen_hi[s0..s1].iter().sum::<f32>() / (s1 - s0) as f32
    }).collect();

    let g_lead_p90 = high(&lead_peaks, 0.90);
    let g_lead_floor = g_lead_p90 * 0.19;
    let hi_p90 = high(&cell_hi, 0.90);
    let active_ms: Vec<f32> = cell_ms.iter().zip(&lead_peaks).filter(|(_, &p)| p > g_lead_floor).map(|(&m, _)| m).collect();
    let ms_lo = quant(&active_ms, 0.16);
    let ms_hi = quant(&active_ms, 0.50).max(ms_lo + 0.5);

    for (g, v) in lead_grid.iter_mut().enumerate() {
        let e_floor = if lead_peaks[g] < g_lead_floor { (lead_peaks[g] / g_lead_floor).powi(2) } else { 1.0 };
        let mean: f32 = v[(58 - LOW) as usize..(86 - LOW) as usize].iter().sum::<f32>() / 28.0;
        let pk = v[(58 - LOW) as usize..(86 - LOW) as usize].iter().copied().fold(0.0f32, f32::max);
        let dom = ((pk / (mean + 1e-6) - 1.25) / 1.35).clamp(0.35, 1.0);
        let ms_g = if st_fac > 0.25 {
            ((cell_ms[g] - ms_lo) / (ms_hi - ms_lo)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let a = g.saturating_sub(28);
        let b = (g + 28).min(ng - 1);
        let loc_hi = quant(&cell_hi[a..=b], 0.80);
        let hi_ref = (0.72 * loc_hi + 0.28 * hi_p90).max(hi_p90 * 0.12);
        let hi_g = ((cell_hi[g] / (hi_ref + 1e-6) - 0.10) / 0.45).clamp(0.25, 1.0);
        let pres = (0.45 * ms_g + 0.30 * dom + 0.25 * hi_g).clamp(0.28, 1.0);
        let att = e_floor * pres;
        for x in v.iter_mut() { *x *= att; }
    }

    pool_repeats(&mut lead_grid, &mut bass_grid);

    let mut m_num = 0.0f32;
    let mut m_den = 0.0f32;
    for g in 0..ng {
        let mut bm = 69;
        let mut bv = 0.0f32;
        for m in 58..86 {
            let v = lead_grid[g][(m - LOW) as usize];
            if v > bv { bv = v; bm = m; }
        }
        if bv > 0.45 {
            m_num += bv * bm as f32;
            m_den += bv;
        }
    }
    let lead_middle = if m_den > 1.0 { (m_num / m_den).clamp(62.0, 76.0) } else { 69.0 };

    let mut lead_on_mod2 = lead_on_mod.clone();
    for g in 0..ng {
        let s0 = (grid[g].0 / 2).min(n_stft - 1);
        if mid_perc_ratio[s0] > 0.42 {
            lead_on_mod2[g] *= 1.25;
        }
        if g % 2 == 1 && lead_on_mod[g] > 1.02 {
            lead_on_mod2[g] *= 1.18;
        }
    }

    let mut key_counts = [0usize; 24];
    for &(r, m) in &keys { key_counts[r + if m { 12 } else { 0 }] += 1; }
    let dom_k = key_counts.iter().enumerate().max_by_key(|x| x.1).unwrap().0;
    let key_changes = keys.windows(2).filter(|w| w[0] != w[1]).count();
    println!("beat {:.1} per minute, key {}{} (changes {})", rate * 60.0 / period, dom_k % 12, if dom_k >= 12 { "m" } else { "" }, key_changes);

    let bass_g = track(&bass_grid, 31, 55, 0.16, 0.17, 0.012, 39.0, 0.008, &bass_on_mod);
    let mut lead_g = track(&lead_grid, 58, 86, 0.35, 0.20, 0.014, lead_middle, 0.012, &lead_on_mod2);

    for g in 1..ng.saturating_sub(1) {
        if let (Some(prev), Some(cur), Some(next)) = (lead_g[g - 1], lead_g[g], lead_g[g + 1]) {
            if prev == next && cur != prev && grid[g].1 - grid[g].0 <= 8 {
                let sc_cur = lead_grid[g][(cur - LOW) as usize];
                let sc_prev = lead_grid[g][(prev - LOW) as usize];
                if sc_cur < sc_prev * 1.45 || lead_on_mod[g] > 0.92 {
                    lead_g[g] = Some(prev);
                }
            }
        }
    }

    let open = |t: &[Option<i32>]| -> Vec<Option<i32>> {
        let mut o = vec![None; frames];
        for (&(a, b), &v) in grid.iter().zip(t) { o[a..b].fill(v); }
        o
    };
    let bass = open(&bass_g);
    let mut lead = open(&lead_g);

    {
        let mut k = 0usize;
        while k < frames {
            if let Some(m) = lead[k] {
                let start = k;
                while k < frames && lead[k] == Some(m) { k += 1; }
                let end = k;
                let into_rest = end == frames || lead[end].is_none();
                if !into_rest && end - start < 20 { continue; }
                let idx = (m - LOW) as usize;
                let mut pk = 0.0f32;
                for f in start..end {
                    let e = lead_sal_f[(f / 2).min(n_stft - 1)][idx];
                    if e > pk { pk = e; }
                }
                let mut trim = end;
                while trim > start + 6 {
                    let ts = ((trim - 1) / 2).min(n_stft - 1);
                    let e = lead_sal_f[ts][idx];
                    let ms_low = st_fac > 0.25 && band_ms[ts] < ms_lo + 0.30 * (ms_hi - ms_lo);
                    if e < pk * 0.24 || (e < pk * 0.38 && ms_low) {
                        trim -= 1;
                    } else {
                        break;
                    }
                }
                if into_rest || end - trim >= 6 {
                    for f in trim..end { lead[f] = None; }
                }
            } else {
                k += 1;
            }
        }
    }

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

    let lead_raw_env: Vec<f32> = spread(frames, |k| {
        if let Some(m) = lead[k] {
            let ef = note_amp(&fast_specs[k], NFFT_FAST, m);
            let t0 = (k / 2).min(n_stft - 1);
            let t1 = (t0 + 1).min(n_stft - 1);
            let frac = (k % 2) as f32 * 0.5;
            let ec = note_amp(&cen_specs[t0], NFFT_MID, m) * (1.0 - frac) + note_amp(&cen_specs[t1], NFFT_MID, m) * frac;
            (ef * ec).sqrt()
        } else {
            0.0
        }
    });
    let sec_raw_env: Vec<f32> = spread(frames, |k| {
        if let Some(m) = second[k] {
            let t0 = (k / 2).min(n_stft - 1);
            let t1 = (t0 + 1).min(n_stft - 1);
            let frac = (k % 2) as f32 * 0.5;
            let s0 = sec_sal_f[t0][(m - LOW) as usize];
            let s1 = sec_sal_f[t1][(m - LOW) as usize];
            s0 * (1.0 - frac) + s1 * frac
        } else {
            0.0
        }
    });

    let mut lead_env = lead_raw_env.clone();
    let mut sec_env = sec_raw_env.clone();
    for (env, raw, notes_arr) in [(&mut lead_env, &lead_raw_env, &lead), (&mut sec_env, &sec_raw_env, &second)] {
        for k in 1..frames.saturating_sub(1) {
            if notes_arr[k].is_some() && notes_arr[k - 1] == notes_arr[k] && notes_arr[k + 1] == notes_arr[k] {
                env[k] = 0.22 * raw[k - 1] + 0.56 * raw[k] + 0.22 * raw[k + 1];
            }
        }
    }
    let zl = high(&lead_env, 0.92);
    let zs = high(&sec_env, 0.90);

    let stft_cents: Vec<Option<f32>> = spread(n_stft, |t| {
        let f = (t * 2).min(frames - 1);
        let m = lead[f].or_else(|| if f + 1 < frames { lead[f + 1] } else { None })?;
        measure_f0_cents(&cen_specs[t], NFFT_MID, m).filter(|c| c.abs() < 80.0)
    });

    let mut lead_per = vec![0u16; frames];
    let mut lead_duty = vec![0x40u8; frames];
    {
        let mut k = 0usize;
        while k < frames {
            if let Some(m) = lead[k] {
                let start = k;
                while k < frames && lead[k] == Some(m) { k += 1; }
                let end = k;
                let len = end - start;
                let p_nom = pulse(m) as i32;
                let hi = p_nom >> 8;
                let p_lo = (hi << 8).max(8);
                let p_hi = ((hi << 8) | 0xFF).min(2047);

                let mut c_arr = vec![0.0f32; len];
                let mut valid = vec![false; len];
                for i in 0..len {
                    let f = start + i;
                    let t0 = (f / 2).min(n_stft - 1);
                    let t1 = (t0 + 1).min(n_stft - 1);
                    let c = match (stft_cents[t0], stft_cents[t1]) {
                        (Some(a), Some(b)) => Some(if f % 2 == 0 { a } else { 0.5 * (a + b) }),
                        (Some(a), None) => Some(a),
                        (None, Some(b)) => Some(b),
                        (None, None) => None,
                    };
                    if let Some(v) = c {
                        c_arr[i] = v.clamp(-65.0, 65.0);
                        valid[i] = true;
                    }
                }
                let mut last_c = 0.0f32;
                for i in 0..len {
                    if valid[i] { last_c = c_arr[i]; } else { c_arr[i] = last_c * 0.6; }
                }
                for _ in 0..2 {
                    let prev = c_arr.clone();
                    for i in 1..len.saturating_sub(1) {
                        c_arr[i] = 0.25 * prev[i - 1] + 0.50 * prev[i] + 0.25 * prev[i + 1];
                    }
                }
                let f_nom = hz(m);
                for i in 0..len {
                    let fk = f_nom * 2f64.powf(c_arr[i] as f64 / 1200.0);
                    let pk = (CPU / (16.0 * fk) - 1.0).round() as i32;
                    lead_per[start + i] = pk.clamp(p_lo, p_hi) as u16;
                }

                let mut eh = [0.0f32; 5];
                let s0 = (start / 2).min(n_stft - 1);
                let s1 = (end.div_ceil(2)).min(n_stft).max(s0 + 1);
                let f0 = f_nom as f32;
                for t in s0..s1 {
                    for h in 0..5 {
                        let fh = f0 * (h + 1) as f32;
                        if fh > 7500.0 { break; }
                        eh[h] += peak_at(&cen_specs[t], NFFT_MID, fh, 0.35);
                    }
                }
                let eo = (eh[1] + eh[3]) / (eh[0] + eh[2] + 1e-6);
                let br = (eh[2] + eh[3] + eh[4]) / (eh[0] + eh[1] + 1e-6);
                let duty = if eo < 0.34 && br < 0.55 { 0x80 } else if br > 0.92 { 0x00 } else { 0x40 };
                for i in 0..len { lead_duty[start + i] = duty; }
            } else {
                k += 1;
            }
        }
    }

    let mut sec_duty = vec![0x80u8; frames];
    {
        let mut k = 0usize;
        while k < frames {
            if let Some(m) = second[k] {
                let start = k;
                while k < frames && second[k] == Some(m) { k += 1; }
                let end = k;
                let s0 = (start / 2).min(n_stft - 1);
                let s1 = (end.div_ceil(2)).min(n_stft).max(s0 + 1);
                let f0 = hz(m) as f32;
                let mut eh = [0.0f32; 4];
                for t in s0..s1 {
                    for h in 0..4 {
                        let fh = f0 * (h + 1) as f32;
                        if fh > 7500.0 { break; }
                        eh[h] += peak_at(&harm_m[t], NFFT_MID, fh, 0.35);
                    }
                }
                let br = (eh[1] + eh[2] + eh[3]) / (eh[0] + 1e-6);
                let duty = if br > 1.35 { 0x40 } else { 0x80 };
                for f in start..end { sec_duty[f] = duty; }
            } else {
                k += 1;
            }
        }
    }

    let mut sec_arp = vec![0u16; frames];
    for (g, &(a, b)) in grid.iter().enumerate() {
        if let Some(m1) = second_g[g] {
            let p1 = pulse(m1);
            let hi1 = p1 >> 8;
            let sc1 = sec_grid[g][(m1 - LOW) as usize];
            let mut chord = vec![m1];
            let mut best2: Option<(i32, f32)> = None;
            for m2 in 48..84 {
                let d = (m2 - m1).abs();
                if d < 3 || d > 9 { continue; }
                let iv = (m2 - m1).rem_euclid(12);
                if !matches!(iv, 3 | 4 | 5 | 7 | 8 | 9) { continue; }
                if (pulse(m2) >> 8) != hi1 { continue; }
                let sc2 = sec_grid[g][(m2 - LOW) as usize];
                if sc2 >= sc1 * 0.76 && best2.map_or(true, |x| sc2 > x.1) {
                    best2 = Some((m2, sc2));
                }
            }
            if let Some((m2, _)) = best2 {
                chord.push(m2);
                let mut best3: Option<(i32, f32)> = None;
                for m3 in 48..84 {
                    if m3 == m1 || m3 == m2 { continue; }
                    let d1 = (m3 - m1).abs();
                    let d2 = (m3 - m2).abs();
                    if d1 < 3 || d2 < 3 || d1 > 10 || d2 > 10 { continue; }
                    let iv1 = (m3 - m1).rem_euclid(12);
                    let iv2 = (m3 - m2).rem_euclid(12);
                    if !matches!(iv1, 3 | 4 | 5 | 7 | 8 | 9) || !matches!(iv2, 3 | 4 | 5 | 7 | 8 | 9) { continue; }
                    if (pulse(m3) >> 8) != hi1 { continue; }
                    let sc3 = sec_grid[g][(m3 - LOW) as usize];
                    if sc3 >= sc1 * 0.72 && best3.map_or(true, |x| sc3 > x.1) {
                        best3 = Some((m3, sc3));
                    }
                }
                if let Some((m3, _)) = best3 { chord.push(m3); }
            }
            for f in a..b {
                let n = chord[(f / 3) % chord.len()];
                sec_arp[f] = pulse(n);
            }
        }
    }

    let rise = |v: &[f32], win: usize| -> Vec<f32> {
        (0..v.len()).map(|k| {
            let f = v[k.saturating_sub(win)..=k].iter().copied().fold(f32::MAX, f32::min);
            (v[k] - f).max(0.0)
        }).collect()
    };
    let hop = (FS as f64 / rate) as usize;
    let mut b2_hi = vec![0.0f32; frames];
    for k in 0..frames {
        let c = mid(k);
        let a = c.saturating_sub(hop / 2).max(2).min(s.len());
        let b = (a + hop).min(s.len());
        if b > a {
            let mut sum = 0.0f32;
            for i in a..b {
                let d2 = s[i] - 2.0 * s[i - 1] + s[i - 2];
                sum += d2 * d2;
            }
            b2_hi[k] = (sum / (b - a) as f32).sqrt();
        }
    }
    let hr_b2 = rise(&b2_hi, 12);
    let (hbz_, hfz_, kz_, sz_) = (high(&hr_b2, 0.96), high(&hi_flux, 0.96), high(&lo_flux, 0.96), high(&sn_flux, 0.96));
    let hi_p90 = high(&hi_energy, 0.90);
    let hi_floor = hi_p90 * 0.16;
    let lo_floor = high(&lo_energy, 0.90) * 0.22;
    let sn_floor = high(&mid_perc_e, 0.90) * 0.30;

    let mut loc_hb2 = vec![hbz_; frames];
    for k in (0..frames).step_by(30) {
        let a = k.saturating_sub(150);
        let b = (k + 150).min(frames);
        let v = quant(&hr_b2[a..b], 0.96).max(hbz_ * 0.35);
        for j in k..(k + 30).min(frames) { loc_hb2[j] = 0.45 * v + 0.55 * hbz_; }
    }

    let mut noise = vec![(0u8, 2u8); frames];
    let mut tri_kick: Vec<Option<u16>> = vec![None; frames];
    let mut kick_t = 0u8;
    let mut kick_v = 0.0f32;
    let mut snare_t = 0u8;
    let mut snare_v = 0.0f32;
    let mut last_k = 0usize;
    let mut last_s = 0usize;
    for k in 0..frames {
        let ts = (k / 2).min(n_stft - 1);
        let l = if lo_energy[k] > lo_floor { (lo_flux[k] / kz_).min(1.4) } else { 0.0 };
        let sn = if mid_perc_e[k] > sn_floor && mid_perc_ratio[ts] > 0.33 { (sn_flux[k] / sz_).min(1.4) } else { 0.0 };
        let h_raw = (0.68 * (hr_b2[k] / loc_hb2[k]).min(1.2) + 0.32 * (hi_flux[k] / hfz_).min(1.2)).min(1.0);
        let h = if hi_energy[k] < hi_floor { h_raw * (hi_energy[k] / hi_floor).powi(2) } else { h_raw };
        let k_pk = k > 0 && k + 1 < frames && lo_flux[k] >= lo_flux[k - 1] && lo_flux[k] >= lo_flux[k + 1];
        let s_pk = k > 0 && k + 1 < frames && sn_flux[k] >= sn_flux[k - 1] && sn_flux[k] >= sn_flux[k + 1];
        let k_loc = lo_flux[k.saturating_sub(14)..=(k + 14).min(frames - 1)].iter().sum::<f32>() / 29.0;
        let s_loc = sn_flux[k.saturating_sub(14)..=(k + 14).min(frames - 1)].iter().sum::<f32>() / 29.0;
        if k_pk && l > 0.42 && lo_flux[k] > k_loc * 1.72 && k >= last_k + 12 {
            kick_t = 2;
            kick_v = l.min(1.0);
            last_k = k;
            if bass[k].is_none() {
                tri_kick[k] = Some(220);
                if k + 1 < frames { tri_kick[k + 1] = Some(540); }
                if k + 2 < frames { tri_kick[k + 2] = Some(960); }
            } else {
                tri_kick[k] = Some(260);
                if k + 1 < frames { tri_kick[k + 1] = Some(620); }
            }
        }
        if s_pk && sn > 0.54 && sn_flux[k] > s_loc * 2.05 && h < 0.78 && k >= last_s + 12 {
            snare_t = 3;
            snare_v = sn.min(1.0);
            last_s = k;
        }
        if snare_t >= 2 {
            let v = ((2.5 + snare_t as f32 * 2.8) * (0.55 + 0.45 * snare_v)).round().clamp(3.0, 12.0) as u8;
            let per = if snare_t == 3 { 7 } else { 8 };
            noise[k] = (v, per);
            snare_t -= 1;
            if kick_t > 0 { kick_t -= 1; }
        } else if kick_t > 0 && !(kick_t == 1 && h > 0.45) {
            let v = ((4.0 + kick_t as f32 * 4.5) * (0.55 + 0.45 * kick_v)).round().clamp(3.0, 14.0) as u8;
            let per = if kick_t == 2 { 14 } else { 13 };
            noise[k] = (v, per);
            kick_t -= 1;
            if snare_t > 0 { snare_t -= 1; }
        } else if h > 0.14 {
            let v = (((h - 0.08) / 0.92).powf(0.8) * 10.0).round().clamp(1.0, 10.0) as u8;
            let per = if h > 0.68 { 4 } else if h > 0.45 { 3 } else { 2 };
            noise[k] = (v, per);
            if snare_t > 0 { snare_t -= 1; }
            if kick_t > 0 { kick_t -= 1; }
        } else if snare_t == 1 {
            let v = (3.5 * (0.55 + 0.45 * snare_v)).round().clamp(2.0, 5.0) as u8;
            noise[k] = (v, 9);
            snare_t = 0;
        }
    }

    let mut regs = silent(frames);
    let mut prev_l_vol = 0u8;
    let mut prev_l_per = 0u16;
    let mut prev_l_duty = 0x40u8;
    let mut rel_t = 0u8;
    for k in 0..frames {
        let r = &mut regs[k];
        if lead[k].is_some() {
            let x = (lead_env[k] / zl).clamp(0.0, 1.15);
            let mut v = (x.powf(0.75) * 14.0).round().clamp(1.0, 15.0) as u8;
            if k > 0 && lead[k - 1] != lead[k] && x > 0.35 {
                v = (v + 1).min(15);
            }
            let p = lead_per[k];
            let d = lead_duty[k];
            r[0] = d | 0x30 | v;
            r[1] = p as u8;
            r[7] = 8 | (p >> 8) as u8;
            prev_l_vol = v;
            prev_l_per = p;
            prev_l_duty = d;
            rel_t = 2;
        } else if rel_t > 0 && prev_l_vol >= 4 && (k + 1 >= frames || lead[k + 1].is_none()) {
            let v = if rel_t == 2 { (prev_l_vol / 2).max(1) } else { (prev_l_vol / 4).max(1) };
            r[0] = prev_l_duty | 0x30 | v;
            r[1] = prev_l_per as u8;
            r[7] = 8 | (prev_l_per >> 8) as u8;
            rel_t -= 1;
        } else {
            rel_t = 0;
        }
        if second[k].is_some() {
            let x = (sec_env[k] / zs).clamp(0.0, 1.1);
            let top = if lead[k].is_some() { 8.0 } else { 11.0 };
            let mut v = (x.powf(0.70) * top).round().clamp(1.0, 15.0) as u8;
            if k > 0 && second[k - 1] != second[k] && x > 0.30 { v = (v + 1).min(15); }
            let p = sec_arp[k];
            r[2] = sec_duty[k] | 0x30 | v;
            r[3] = p as u8;
            r[8] = 8 | (p >> 8) as u8;
        }
        if let Some(p) = tri_kick[k] {
            r[4] = p as u8;
            r[9] = 0xF8 | (p >> 8) as u8;
        } else if let Some(n) = bass[k] {
            let p = triangle(n);
            r[4] = p as u8;
            r[9] = 0xF8 | (p >> 8) as u8;
        } else if k > 0 {
            r[4] = regs_low(&bass, k);
        }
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
