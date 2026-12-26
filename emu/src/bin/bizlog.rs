use mm2emu::*;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let un = |h: &str| (0..h.len() / 2).map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<u8>>();
    let l: Vec<Vec<u8>> = std::fs::read_to_string(&a[0]).unwrap().lines().map(|x| un(x.trim())).collect();
    let mut n = Nes::new(Rom::load(&mm2emu::rom_path()), 0, a.get(2).map_or(0, |x| x.parse().unwrap()), 0);
    n.dmc_timer = 1014;
    n.nmi_fast = true;
    n.odd = false;
    n.eval_shift = 3;
    mm2emu::default_ram(&mut n);
    n.log_on = true;
    let mut o = vec![];
    let mut c = 0;
    let mut ending = None;
    for i in 0..l[0].len() + 60 {
        let p = [l[0].get(i).copied().unwrap_or(0), l[1].get(i).copied().unwrap_or(0)];
        n.pads = p;
        let f = n.frame;
        while n.frame == f {
            if n.pc == 0xC269 && n.ram[0x23] == 0x4C && ending.is_none() {
                ending = Some((i, n.log.len(), n.cycles));
            }
            n.step();
        }
        for _ in &n.log[c..] {
            o.push(format!("|..|{}|{}|\n", mm2emu::movie::pad_str(p[0]), mm2emu::movie::pad_str(p[1])));
        }
        c = n.log.len();
        if i + 1 == l[0].len() {
            println!("inputs {} records {} frame {}", i + 1, c, n.frame);
        }
    }
    println!("ending jump (frame, record, cycle) {:?}", ending);
    if a.len() < 3 {
        o.remove(0);
    }
    std::fs::write(&a[1], o.concat()).unwrap();
}
