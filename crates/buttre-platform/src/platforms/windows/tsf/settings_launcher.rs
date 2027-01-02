// SPDX-License-Identifier: GPL-3.0-only
//! Launch `buttre.exe` helper modes (`--config`, `--hook`) from inside a TSF
//! host application.
//!
//! The text service is a DLL loaded into Word, Notepad, Terminal…; `buttre.exe`
//! is installed next to that DLL. Spawning it directly keeps all Win32/TSF
//! layout-switching (`--hook`) and UI loops (`--config`) completely outside the
//! host application's COM callback stack.

use std::path::PathBuf;
use std::process::Command;

/// `buttre.exe` next to this DLL.
fn buttre_exe() -> Option<PathBuf> {
    let dll = super::registration::get_dll_path().ok()?;
    Some(dll.parent()?.join("buttre.exe"))
}

/// Start `buttre.exe --config`. Failures are logged and swallowed: a host
/// that forbids child processes (some sandboxed apps) must not lose its IME
/// over a settings click.
pub fn open_settings() {
    let Some(exe) = buttre_exe() else {
        tracing::warn!("settings: cannot locate buttre.exe next to the text service DLL");
        return;
    };
    match Command::new(&exe).arg("--config").spawn() {
        Ok(_) => tracing::debug!("settings: started {exe:?} --config"),
        Err(e) => tracing::warn!("settings: could not start {exe:?}: {e}"),
    }
}

/// Switch to Hook mode (`ADR-0006`): persist `enabled = true` with
/// `current_method` to `settings.toml` so Hook starts ready to type in the same
/// method, then spawn `buttre.exe --hook` (which switches the Windows session
/// keyboard away from `buttre Vietnamese` outside this COM callback stack).
pub fn open_hook(current_method: &str) {
    crate::shared::method_menu::persist_command(true, Some(current_method));
    let Some(exe) = buttre_exe() else {
        tracing::warn!("hook: cannot locate buttre.exe next to the text service DLL");
        return;
    };
    match Command::new(&exe).args(["--hook", "--from-tsf"]).spawn() {
        Ok(_) => tracing::debug!("hook: started {exe:?} --hook"),
        Err(e) => tracing::warn!("hook: could not start {exe:?} --hook: {e}"),
    }
}
