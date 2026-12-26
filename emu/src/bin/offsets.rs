use mm2emu::*;

fn un(h: &str) -> Vec<u8> {
    (0..h.len() / 2).map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap()).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let l: Vec<Vec<u8>> = std::fs::read_to_string(&a[0]).unwrap().lines().map(|x| un(x.trim())).collect();
    let rom = Rom::load(&mm2emu::rom_path());
    let strict = a.get(3).map_or(false, |x| x == "strict");
    let next = std::sync::atomic::AtomicU32::new(0);
    let out = std::sync::Mutex::new(vec![]);
    let (from, count): (u32, u32) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    std::thread::scope(|s| {
        for _ in 0..3 {
            let (next, out, l, rom) = (&next, &out, &l, &rom);
            s.spawn(move || loop {
                let z = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if z >= count {
                    return;
                }
                let k = from + z;
                let mut n = Nes::new(rom.clone(), 0, k, 1);
                n.dmc_timer = 1014;
                default_ram(&mut n);
                n.eval_keep = strict;
                n.eval_shift = if strict { 9 } else { 0 };
                let (mut wall, mut back, mut crash, mut read, mut end) = (0u8, false, None, 0u8, false);
                let len = l[0].len();
                for i in 0..len + 12 {
                    n.pads = [l[0].get(i).copied().unwrap_or(0), l[1].get(i).copied().unwrap_or(0)];
                    let f = n.frame;
                    while n.frame == f && !n.jammed {
                        if i + 100 > len {
                            if n.pc == 0x36A0 && crash.is_none() {
                                crash = Some((n.line, n.dot, n.ram[0x6C0]));
                            }
                            if n.pc == 0x36A4 && crash.is_some() && read == 0 {
                                n.step();
                                read = if n.pc == 0x2020 { 0x20 } else { n.ppu_bus };
                                continue;
                            }
                            end |= n.pc == 0xC269 && crash.is_some();
                            if n.pc == 0xFFE0 || end {
                                break;
                            }
                        }
                        n.step();
                    }
                    if i + 1000 == len {
                        wall = n.ram[0x14];
                    }
                    back |= i + 1000 > len && i + 26 < len && n.ram[0x20] >= 0xF0 && n.ram[0x6C0] > 0;
                    if end || n.jammed || (i + 100 > len && n.pc == 0xFFE0) {
                        break;
                    }
                }
                out.lock().unwrap().push((k, format!("wall {} back {} crash {} read {} ending {}", if wall == 0xF7 { "yes" } else { "no " }, if back { "yes" } else { "no " }, crash.map_or("none".into(), |c| format!("line {} dot {:3} health {}", c.0, c.1, c.2)), if crash.is_some() { format!("{:02X}", read) } else { "--".into() }, if end { "YES" } else { "no" })));
            });
        }
    });
    let mut o = out.into_inner().unwrap();
    o.sort();
    for x in o {
        println!("{} {}", x.0, x.1);
    }
}
