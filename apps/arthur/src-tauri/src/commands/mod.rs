pub mod ai;
pub mod captures;
pub mod distill;
pub mod evolution;
pub mod graph;
pub(crate) mod graph_v2;
pub mod integration;
pub mod lineage;
pub mod link;
#[cfg(not(any(mobile, feature = "mac-app-store")))]
pub mod nexus_studio;
pub mod pairing;
pub mod project_master;
pub mod projects;
pub mod recall;
pub mod runtime_info;
#[cfg(not(any(mobile, feature = "mac-app-store")))]
pub mod sentry_setup;
pub mod speech;
pub mod sync;
pub mod sync_run;
pub mod voice;

/// A helper process started without a console window. Nexus runs on `node.exe`, a console program,
/// so on Windows every call from Arthur (a windowed app) would otherwise flash a terminal window.
pub(crate) fn without_console(command: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}
