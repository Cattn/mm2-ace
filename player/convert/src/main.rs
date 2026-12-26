mod music;
mod video;
use video::*;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let opt = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
    let has = |n: &str| a.iter().any(|x| x == n);
    let file = a.first().filter(|x| !x.starts_with("--")).expect("give a video file");
    let ffmpeg = opt("--ffmpeg").or_else(|| std::env::var("FFMPEG").ok()).unwrap_or("ffmpeg".into());
    let sharp = opt("--preset").as_deref() == Some("contrast");
    let look = Look { threshold: opt("--threshold").map_or(0.5, |x| x.parse().unwrap()), dither: !sharp && !has("--no-dither"), stretch: !sharp && !has("--no-stretch"), invert: has("--invert") };
    let start = opt("--start").map_or(0.0, |x| x.parse().unwrap());
    let secs: Option<f64> = opt("--seconds").map(|x| x.parse().unwrap());
    let ahead = opt("--ahead").map_or(8, |x| x.parse().unwrap());
    let clip = load(&ffmpeg, file, &look, start, secs);
    println!("{} pictures at {} fps", clip.frames.len(), clip.fps);
    let p = schedule(&clip, opt("--tiles").map_or(player_tools::player::TILES, |x| x.parse().unwrap()), ahead, !has("--no-swap"));
    println!("{} NES frames, wrong pixels mean {:.3}% worst {:.2}%, free tile slots {:.0}%", p.tiles.len(), p.wrong * 100.0, p.worst * 100.0, p.idle * 100.0);
    let n = p.tiles.len();
    let regs = if has("--mute") { music::silent(n) } else {
        let t = std::time::Instant::now();
        let s = music::sound(&ffmpeg, file, start, secs);
        if s.0.is_empty() { music::silent(n) } else {
            let g = music::write(&s, n, RATE);
            println!("music {:.1?}, lead {} second {} bass {} of {n} frames", t.elapsed(), g.lead.iter().flatten().count(), g.second.iter().flatten().count(), g.bass.iter().flatten().count());
            if let Some(f) = opt("--notes") {
                let t: String = (0..n).map(|k| format!("{k} {:?} {:?} {:?} {:?}\n", g.lead[k], g.second[k], g.bass[k], g.noise[k])).collect();
                std::fs::write(f, t.replace("Some(", "").replace("None", "-").replace(')', "").replace('(', "")).unwrap();
            }
            g.regs
        }
    };
    if let Some(f) = opt("--wav") {
        let v = music::play(&regs, RATE);
        let mut b: Vec<u8> = vec![];
        let len = v.len() as u32 * 2;
        b.extend(b"RIFF"); b.extend((36 + len).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes()); b.extend([1, 0, 1, 0]);
        b.extend(44100u32.to_le_bytes()); b.extend(88200u32.to_le_bytes()); b.extend([2, 0, 16, 0]); b.extend(b"data"); b.extend(len.to_le_bytes());
        for x in v { b.extend(((x * 32767.0).clamp(-32767.0, 32767.0) as i16).to_le_bytes()); }
        std::fs::write(f, b).unwrap();
    }
    if let Some(f) = opt("--preview") { let mut o = vec![]; for s in &p.shown { o.extend(picture(s)); } std::fs::write(f, o).unwrap(); }
    let mask = |k: usize| if p.flip[k] { u64::MAX } else { 0 };
    let mut o = vec![];
    for (k, t) in p.tiles.iter().enumerate() {
        for i in 0..player_tools::player::TILES {
            let (c, v) = t.get(i).copied().unwrap_or((0, p.shown[k][0]));
            o.extend(player_tools::player::address(c + 32).to_be_bytes());
            o.extend((v ^ mask(k)).to_be_bytes());
        }
        let mut g = regs[k];
        if p.flip[k] { g[5] |= 0x80; }
        o.extend(g);
    }
    let mut quiet = music::silent(1)[0];
    if p.flip[n - 1] { quiet[5] |= 0x80; }
    for _ in 0..30 {
        for _ in 0..player_tools::player::TILES {
            o.extend(player_tools::player::address(32).to_be_bytes());
            o.extend((p.shown[n - 1][0] ^ mask(n - 1)).to_be_bytes());
        }
        o.extend(quiet);
    }
    if let Some(f) = opt("--stream") { std::fs::write(f, &o).unwrap(); }
    if let Some(f) = a.get(1).filter(|x| x.ends_with(".bk2")) {
        let r = player_tools::make::build("player/data/loop.txt", &o);
        player_tools::bk2::write(f, r.recs.iter().map(|x| x.0), "Rockman 2 video player. Controller input only, from power-on.");
        std::fs::write(format!("{f}.ram"), &r.n.ram[..]).unwrap();
        println!("{f}: {} input records, {} frames, {:.1} KB of video and sound per second", r.recs.len(), r.n.frame, player_tools::player::RECS as f64 * 10.0 * RATE / 1000.0);
    }
}
