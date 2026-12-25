pub mod cpu;
pub mod movie;
pub mod nes;
pub use nes::*;
pub mod mm2;

pub fn rom_path() -> String {
    std::env::var("MM2_ROM").unwrap_or_else(|_| "rom/mm2.nes".into())
}
