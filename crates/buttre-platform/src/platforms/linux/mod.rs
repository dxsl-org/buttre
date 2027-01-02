//! buttre Linux Input Method
//!
//! Supports IBus via D-Bus (zbus 3).

#![cfg(target_os = "linux")]

pub mod backend_detect;
pub mod ibus;
pub mod ibus_bus;
pub mod ibus_engines;
mod ibus_props;
pub mod kwin_ime;
pub mod wayland;

/// Tri-surface sync moved to `shared/` (the macOS IMKit host runs the same
/// watchers); re-exported here so every existing `platforms::linux::*_sync`
/// path — including `main.rs`'s — keeps compiling unchanged.
pub use crate::shared::{learning_sync, macro_sync, method_sync};

/// Composition semantics shared with the macOS FFI — see `shared/engine_bridge.rs`.
pub use crate::shared::engine_bridge;

/// Engine-mode entry with backend auto-detection (`buttre --ime`):
/// Wayland-native `zwp_input_method_v2` when the compositor supports it and
/// no other IME owns the seat; otherwise IBus (GNOME/Mutter, X11). The
/// `--ibus` flag still forces the IBus component — that is what ibus-daemon
/// spawns per the component XML.
///
/// Exits without serving when the session's typing path is IBus or fcitx5
/// — the same verdict the tray stands down on. fcitx5 binds the
/// compositor's single input-method slot too: with both started at login
/// (`exec fcitx5` + `exec buttre --ime` in a Hyprland/sway config) whichever
/// won the race typed, and fcitx5 — the framework the tray deferred to —
/// could be left with no input at all. Waits like `--autostart` for a
/// configured daemon still starting.
pub fn run_engine_auto() -> anyhow::Result<()> {
    use crate::shared::method_owner::{settled_surface, SurfacePath as S};
    if let surface @ (S::LinuxIbus | S::LinuxFcitx5 | S::LinuxFcitx5NoAddon) =
        settled_surface(std::time::Duration::from_secs(30))
    {
        tracing::info!("{surface:?} serves this session; buttre --ime not needed, exiting");
        return Ok(());
    }
    if std::env::var("WAYLAND_DISPLAY").is_ok() {
        match wayland::run_engine() {
            Err(e) if e.downcast_ref::<wayland::Unavailable>().is_some() => {
                tracing::info!("{e}; falling back to IBus");
            }
            other => return other,
        }
    } else {
        tracing::info!("No WAYLAND_DISPLAY; using the IBus backend");
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(ibus_bus::run_engine())
}

/// Start background lifecycle monitors for a standalone Wayland-native
/// `buttre --ime` engine (Niri, COSMIC, sway, Hyprland, labwc — never KWin,
/// where KWin owns process start/stop):
///
/// 1. Watch `~/.config/buttre/wayland-ime.stop` so clicking `"Thoát"` in the
///    tray stops even an externally launched `buttre --ime` and releases the
///    exclusive `zwp_input_method_v2` seat immediately.
/// 2. Re-check the session every 5 seconds (same 2-agreeing-probes rule as the
///    tray): if the user starts `fcitx5` or `ibus-daemon` mid-session, stand
///    down and release the Wayland seat instead of blocking the other IME.
pub fn spawn_wayland_lifecycle_monitors() {
    if kwin_ime::manages_buttre_ime() {
        return;
    }

    let initial_token = method_sync::read_wayland_ime_stop_token();
    if let Some(dir) = method_sync::wayland_stop_file_path()
        .and_then(|p| p.parent().map(std::path::Path::to_path_buf))
    {
        crate::fs_watch::spawn_dir_watch("wayland_stop", dir, move |_cue| {
            if method_sync::read_wayland_ime_stop_token() != initial_token {
                tracing::info!("Wayland IME received stop request from tray; releasing seat");
                std::process::exit(0);
            }
        });
    }

    std::thread::spawn(move || {
        use crate::shared::method_owner::{self, MethodOwner};
        let mut agreeing = 0u8;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let surface = method_owner::current_surface();
            if method_owner::owner_of(surface) == MethodOwner::Os {
                agreeing += 1;
                if agreeing >= 2 {
                    tracing::info!(
                        "{surface:?} now serves this session; releasing Wayland input-method seat"
                    );
                    std::process::exit(0);
                }
            } else {
                agreeing = 0;
            }
        }
    });
}

use crate::PlatformBackend;
use anyhow::Result;
use buttre_core::state::{Settings, StateObserver};
use buttre_core::{Action, Keyboard};
use std::sync::{Arc, Mutex, RwLock};

/// Linux backend — tray-side companion.
///
/// - On IBus / fcitx5 (`MethodOwner::Os`), the tray never runs at all.
/// - On KDE Plasma Wayland, KWin spawns and owns `buttre --ime` itself.
/// - On standalone Wayland-native compositors (Niri, COSMIC, sway, Hyprland,
///   labwc), [`LinuxBackend::init`] spawns `buttre --ime` as a managed child
///   so launching `buttre` (`buttre.desktop`) or `buttre --autostart` starts
///   BOTH the status-bar icon and the Wayland IME engine in one step, and
///   `"Thoát"` / OS-takeover tears it down cleanly so the seat is freed.
pub struct LinuxBackend {
    enabled: bool,
    ime_child: Mutex<Option<std::process::Child>>,
}

impl LinuxBackend {
    /// Terminate the managed `buttre --ime` child (if any) and, when
    /// `signal_external` is true (`"Thoát"`), bump the shared stop token so an
    /// externally launched `buttre --ime` releases the Wayland seat too.
    pub fn stop_wayland_ime(&self, signal_external: bool) {
        if signal_external {
            if let Err(e) = method_sync::request_wayland_ime_stop() {
                tracing::warn!("LinuxBackend: failed to write Wayland IME stop token: {e}");
            }
        }
        if let Ok(mut guard) = self.ime_child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

impl Drop for LinuxBackend {
    fn drop(&mut self) {
        self.stop_wayland_ime(false);
    }
}

impl PlatformBackend for LinuxBackend {
    fn new() -> Result<Self> {
        Ok(Self {
            enabled: false,
            ime_child: Mutex::new(None),
        })
    }

    fn init(&mut self, _keyboard: Arc<RwLock<Option<Keyboard>>>) -> Result<()> {
        use crate::shared::method_owner::{self, SurfacePath};
        let surface = method_owner::current_surface();
        if surface == SurfacePath::LinuxWaylandNative && !kwin_ime::manages_buttre_ime() {
            match std::env::current_exe() {
                Ok(exe) => match std::process::Command::new(&exe)
                    .arg("--ime")
                    .stdin(std::process::Stdio::null())
                    .spawn()
                {
                    Ok(child) => {
                        tracing::info!(
                            "LinuxBackend: spawned Wayland-native engine (`{} --ime`, pid={})",
                            exe.display(),
                            child.id()
                        );
                        if let Ok(mut guard) = self.ime_child.lock() {
                            *guard = Some(child);
                        }
                    }
                    Err(e) => {
                        tracing::warn!("LinuxBackend: failed to spawn `buttre --ime`: {e}");
                    }
                },
                Err(e) => {
                    tracing::warn!("LinuxBackend: cannot resolve current_exe for `--ime`: {e}");
                }
            }
        } else {
            tracing::info!("Linux backend: tray mode only (surface={surface:?})");
        }
        Ok(())
    }

    fn process_key(&mut self, _key: char) -> Action {
        Action::DoNothing
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn cleanup(&mut self) {
        self.stop_wayland_ime(false);
    }
}

impl StateObserver for LinuxBackend {
    /// Tray-side half of the method sync (B5): persist the chosen method so
    /// the daemon-spawned engine's watcher picks it up. "english" and custom
    /// TOML ids are skipped by `write_method` — IBus enable/disable is the
    /// OS input-source switcher's job.
    fn on_method_changed(&self, method: &str, enabled: bool) {
        tracing::info!("LinuxBackend: method changed to {method} (enabled={enabled})");
        if let Err(e) = method_sync::write_method(method) {
            tracing::warn!("LinuxBackend: method sync write failed: {e}");
        }
    }

    fn on_settings_changed(&self, _settings: &Settings) {}
}
