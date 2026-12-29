pub(crate) mod lease;
pub(crate) mod instance;
pub(crate) mod shortcut;
mod desktop;
pub(crate) mod dll_search;
pub(crate) use desktop::{open, startup_error};
pub(crate) mod checks;
mod approval;
mod dxr;
mod launch;
mod pagefile;
pub(crate) mod review;
pub(crate) use review::{apply as setup_apply, preview as setup_preview};
mod paths;
mod profile;
pub(crate) use launch::*;
pub(crate) use profile::*;
mod hardware;
pub(crate) use hardware::{detect, primary_display};
pub(crate) use paths::*;

use crate::config::Config;
use anyhow::Result;
use std::path::Path;
pub(crate) fn ready(_: &Path) -> Result<()> {
    Ok(())
}
pub(crate) fn accept(_: &Path, _: bool) -> Result<Config> {
    anyhow::bail!("Linux settings import is unavailable")
}
pub(crate) fn dry_check(_: Config) -> Result<String> {
    anyhow::bail!("Linux setup is unavailable")
}
pub(crate) fn install_compiler(_: bool) -> Result<String> {
    anyhow::bail!("Linux compiler setup is unavailable")
}
pub(crate) fn host_facts(_: &Path, _: &Config, facts: super::Capabilities) -> super::Capabilities {
    facts
}

/// Direct3D 12's answers for the card POI would use, or `None` when they could
/// not be read in time (the launch check then relies on the card's name alone).
pub(crate) fn gpu_caps() -> Option<crate::hardware::GpuCaps> {
    let card = hardware::adapters().into_iter().next()?;
    let caps = dxr::caps_timeout((card.luid.LowPart, card.luid.HighPart), std::time::Duration::from_secs(8))?;
    Some(crate::hardware::GpuCaps { device: caps.device, mesh_shaders: caps.mesh_shaders })
}
