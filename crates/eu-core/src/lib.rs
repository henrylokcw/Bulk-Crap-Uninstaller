//! `eu-core`: Core uninstaller engine for EasyUninstaller.
//!
//! Provides multi-source Windows application discovery, quiet/interactive bulk uninstall
//! orchestration, uninstaller website popup blocking, Sift4 confidence-scored leftover
//! detection, safe Recycle Bin & registry backup deletion, startup management, and
//! persistent settings.

pub mod browser_guard;
pub mod classifier;
pub mod confidence;
pub mod discovery;
pub mod export;
pub mod junk;
pub mod lnk;
pub mod locks;
pub mod model;
pub mod platform;
pub mod safety;
pub mod settings;
pub mod sift4;
pub mod startup;
pub mod uninstall;

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
