pub mod debugger;
pub mod hardware;
pub mod launchers;
pub mod mrpack;
pub mod profiles;
pub mod system_opt;
pub mod updater;

use clap::ValueEnum;

pub const INSTANCE_NAME: &str = "FaloonAI 26.3";

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum, Debug)]
pub enum CliProfile {
    Auto,
    Potato,
    Low,
    Balanced,
    High,
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum, Debug)]
pub enum CliLauncher {
    Auto,
    Freesm,
    Prism,
    Modrinth,
    CurseForge,
    TLauncher,
    Legacy,
    Minecraft,
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum, Debug, Default)]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

impl UpdateChannel {
    pub fn as_str(&self) -> &'static str {
        match self {
            UpdateChannel::Stable => "stable",
            UpdateChannel::Beta => "beta",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        if s.trim().eq_ignore_ascii_case("beta") {
            UpdateChannel::Beta
        } else {
            UpdateChannel::Stable
        }
    }
}
