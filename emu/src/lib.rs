pub mod cpu;
pub mod movie;
pub mod nes;
pub use nes::*;
pub mod mm2;

pub fn default_ram(n: &mut Nes) {
    for i in 0..0x800 {
        n.ram[i] = if i & 4 != 0 { 0xFF } else { 0 };
    }
}

pub fn rom_path() -> String {
    std::env::var("MM2_ROM").unwrap_or_else(|_| "rom/mm2.nes".into())
}
