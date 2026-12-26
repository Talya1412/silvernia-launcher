pub mod config;
pub mod game;
pub mod ini;
pub mod process;
pub mod presets;
pub mod readers;
pub mod mods_scan;
pub mod dpapi;
pub mod translate;
pub mod update;
pub mod misc;
pub mod status;
pub mod vietnam;
pub mod workshop;

pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub mod catalog;
pub mod filters;
pub mod repair;
pub mod agentbridge;
pub mod detail;
pub mod clip;
pub mod deploy;
pub mod diagnostics;
pub mod smartdetect;
pub mod shots;

pub mod mods;
pub mod host;
pub mod writes;
pub mod net;
pub mod workshopdl;

pub mod syncextra;

pub fn test_offline() -> bool {
    match std::env::var("SP_TEST_OFFLINE") {
        Ok(p) if !p.is_empty() => std::path::Path::new(&p).exists(),
        _ => false,
    }
}
