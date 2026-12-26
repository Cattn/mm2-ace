pub mod asm;
pub mod bk2;
pub mod movie;
pub mod make;
pub mod player;
pub mod real;

pub fn rom_path() -> String {
    std::env::var("MM2_ROM").unwrap_or("rom/mm2.nes".into())
}

pub fn pads(path: &str) -> [Vec<u8>; 2] {
    let t = std::fs::read_to_string(path).unwrap();
    let mut l = t.lines().map(|h| (0..h.trim().len() / 2).map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<u8>>());
    [l.next().unwrap(), l.next().unwrap()]
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02X}", x)).collect::<Vec<_>>().join(" ")
}
