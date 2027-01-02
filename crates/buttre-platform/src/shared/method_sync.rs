//! Tray↔engine input-method sync (debug report B5).
//!
//! The tray app and the ibus-daemon-spawned engine are separate processes;
//! `~/.config/buttre/method` is the single source of truth between them:
//!
//! - tray side: `LinuxBackend::on_method_changed` → [`write_method`]
//!   (atomic temp+rename, so the engine never reads a torn file);
//! - engine side: a [`spawn_watcher`] thread (notify, same pattern as
//!   `shared/config_watcher.rs`) re-reads on change and bumps
//!   [`MethodState`]'s generation; each engine object compares generations
//!   per keystroke (one atomic load) and rebuilds its `Keyboard` lazily.
//!
//! "english" IS a synced method id: it means engine-side passthrough (the
//! Unikey model — the engine stays the active IBus engine but stops composing,
//! `EngineBridge::passthrough`). It deliberately does NOT switch the OS input
//! source: on GNOME the Shell owns source state (an external `SetGlobalEngine`
//! desyncs its indicator and is reverted on the next focus change), and when
//! the user has no English xkb source there is no meaningful target anyway.
//! The OS input-source switcher (Super+Space, buttre ⇄ another source) remains
//! an ORTHOGONAL mechanism, mirrored one-way engine→tray via the `enabled`
//! file below — never written by the tray.
//!
//! The LAST hop (engine → GNOME top-bar radio repaint) has its own contract —
//! `RegisterProperties` alone is ignored by GNOME Shell after the first
//! registration; see `ibus_props.rs` module docs ("Panel repaint contract")
//! before touching any property emission.

use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Built-in method ids ("english" = passthrough, no keyboard — see module
/// docs). NOT the full vocabulary of the sync channel: custom ids whose
/// `{id}.toml` exists in the custom keyboards dir are also admitted (see
/// [`is_engine_method`]). Anything else falls back to telex on read and is
/// skipped on write (a bogus id silently degrading to telex would be more
/// surprising than the switch not applying to IBus).
pub const KNOWN_METHODS: [&str; 4] = ["telex", "vni", "nom", "english"];

/// True when `id` names a method the engine can build: a built-in, or a
/// custom keyboard whose TOML exists in one of the keyboard dirs right now.
///
/// Mirrors the engine's own load rule (`EngineBridge::build_keyboard` on
/// Linux, `KeyboardManager::set_method` on Windows/macOS — both try
/// `keyboards/{id}.toml` for any non-builtin id), so an id admitted here is
/// exactly one the engine will resolve — a deleted-while-active custom TOML
/// degrades to telex on the next read instead of leaving a dangling id.
///
/// `pub`: also the validation gate for ids arriving through `buttre-ffi`
/// (the fcitx5 addon) — `build_keyboard` itself is lenient (unknown id →
/// telex fallback), so rejecting bogus ids must happen at the boundary.
pub fn is_engine_method(id: &str) -> bool {
    is_engine_method_in(id, &buttre_core::vietnamese::keyboard_dirs())
}

/// [`is_engine_method`] against explicit keyboard dirs — the testable core
/// (`keyboard_dirs()` is ambient: resource / exe / cwd / user / package dir).
///
/// `pub(crate)` so the IBus panel (`ibus_props::method_for_activation`)
/// validates `PropertyActivate` names with the same rule the sync channel
/// enforces.
pub(crate) fn is_engine_method_in<P: AsRef<Path>>(id: &str, keyboard_dirs: &[P]) -> bool {
    KNOWN_METHODS.contains(&id)
        || keyboard_dirs
            .iter()
            .any(|dir| is_valid_custom_id_in(id, dir.as_ref()))
}

/// True when `{id}.toml` exists in `custom_dir` AND `id` is a safe filename
/// stem. The method file and `PropertyActivate` names are attacker-writable
/// inputs interpolated into a path, so ids containing a path separator or
/// `..` are rejected BEFORE the join — never probe outside the keyboards dir.
///
/// Lowercase-only: `read_method_from` lowercases whatever it reads, so an id
/// with an uppercase letter could be written but never read back on a
/// case-sensitive filesystem. Rejecting it here keeps every surface
/// consistent (not offered, not written, telex on read) instead of leaving a
/// menu entry that half-works — custom keyboard FILENAMES must be lowercase.
fn is_valid_custom_id_in(id: &str, custom_dir: &Path) -> bool {
    !id.is_empty()
        && !id.contains(['/', '\\'])
        && !id.contains("..")
        && id == id.to_lowercase()
        && custom_dir.join(format!("{id}.toml")).is_file()
}

/// `~/.config/buttre/method`
pub fn method_file_path() -> Option<PathBuf> {
    dirs::config_dir().map(|p| p.join("buttre/method"))
}

/// Atomically write the method id (temp file + rename in the same dir).
/// Ids that are neither built-in nor a present custom TOML are skipped —
/// see [`is_engine_method`].
pub fn write_method(method: &str) -> Result<()> {
    if !is_engine_method(method) {
        tracing::debug!("method_sync: skipping non-engine method {method:?}");
        return Ok(());
    }
    let path = method_file_path().ok_or_else(|| anyhow!("no XDG config directory"))?;
    write_method_to(&path, method)
}

/// No-op when the file already holds `method`: every watcher of this file
/// (tray, engines) reads a change event as a NEW choice — the tray turns the
/// IME on for one — so a same-value rewrite (the tray re-persisting the
/// method on an on/off toggle) must not produce an event at all.
fn write_method_to(path: &Path, method: &str) -> Result<()> {
    if std::fs::read_to_string(path).is_ok_and(|c| c == method) {
        return Ok(());
    }
    let dir = path
        .parent()
        .ok_or_else(|| anyhow!("method path has no parent"))?;
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(".method.tmp");
    std::fs::write(&tmp, method)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Read the method id from a file, normalizing to an admitted id (fallback:
/// telex — matching the engine's historical default). Custom ids are matched
/// lowercase, so custom TOML filenames must be lowercase to round-trip.
fn read_method_from(path: &Path) -> String {
    read_method_from_in(path, &buttre_core::vietnamese::keyboard_dirs())
}

/// [`read_method_from`] against explicit keyboard dirs (testable core).
fn read_method_from_in<P: AsRef<Path>>(path: &Path, keyboard_dirs: &[P]) -> String {
    if let Ok(content) = std::fs::read_to_string(path) {
        let method = content.trim().to_lowercase();
        if is_engine_method_in(&method, keyboard_dirs) {
            return method;
        }
        if !method.is_empty() {
            tracing::warn!("method_sync: unknown method {method:?}, defaulting to telex");
        }
    }
    "telex".to_string()
}

/// Read the current method id from the shared file (telex fallback).
///
/// Public so the tray's Store-B watcher can converge on engine-side writes
/// (an IBus-panel switch lands here); mirrors [`MethodState::load`]'s read.
pub fn read_method() -> String {
    method_file_path()
        .map(|p| read_method_from(&p))
        .unwrap_or_else(|| "telex".to_string())
}

/// `~/.config/buttre/enabled` — the engine's active/disabled state ("1"/"0").
///
/// Separate from the `method` file so enable/disable never pollutes the method
/// ids (`KNOWN_METHODS`): the engine is the SOLE writer (on `Enable`/`Disable`
/// from the daemon when buttre becomes / stops being the global engine), and
/// the tray is the sole reader — so the tray can mirror an OS input-source
/// switch (buttre ⇄ English) that never touches Store B.
pub fn enabled_file_path() -> Option<PathBuf> {
    dirs::config_dir().map(|p| p.join("buttre/enabled"))
}

/// Atomically persist the engine's enabled state (temp file + rename).
pub fn write_enabled(enabled: bool) -> Result<()> {
    let path = enabled_file_path().ok_or_else(|| anyhow!("no XDG config directory"))?;
    let dir = path
        .parent()
        .ok_or_else(|| anyhow!("enabled path has no parent"))?;
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(".enabled.tmp");
    std::fs::write(&tmp, if enabled { "1" } else { "0" })?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

/// Read the engine's enabled state. Absent/unreadable ⇒ `true` (enabled): the
/// tray only ACTS on this from a watcher event (never at startup), so a missing
/// file must not spuriously disable — it means "no disable has happened".
pub fn read_enabled() -> bool {
    enabled_file_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| s.trim() != "0")
        .unwrap_or(true)
}

/// `~/.config/buttre/wayland-ime.stop` — monotonic stop counter written by the
/// Linux tray on `"Thoát"` so any running standalone `buttre --ime` process
/// (even one started externally from a compositor config or terminal) exits
/// cleanly and releases the exclusive `zwp_input_method_v2` seat.
pub fn wayland_stop_file_path() -> Option<PathBuf> {
    dirs::config_dir().map(|p| p.join("buttre/wayland-ime.stop"))
}

fn read_stop_token_from(path: &Path) -> u64 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn write_stop_token_to(path: &Path) -> Result<u64> {
    let next = read_stop_token_from(path).wrapping_add(1).max(1);
    let dir = path
        .parent()
        .ok_or_else(|| anyhow!("wayland stop path has no parent"))?;
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(".wayland-ime.stop.tmp");
    std::fs::write(&tmp, next.to_string())?;
    std::fs::rename(&tmp, path)?;
    Ok(next)
}

/// Read the current Wayland IME stop counter (`0` when absent).
pub fn read_wayland_ime_stop_token() -> u64 {
    wayland_stop_file_path()
        .map(|p| read_stop_token_from(&p))
        .unwrap_or(0)
}

/// Atomically bump the Wayland IME stop counter so standalone `buttre --ime`
/// processes release the Wayland seat and exit.
pub fn request_wayland_ime_stop() -> Result<u64> {
    let path = wayland_stop_file_path().ok_or_else(|| anyhow!("no XDG config directory"))?;
    write_stop_token_to(&path)
}

/// Current method + change generation, shared between the watcher thread,
/// the factory (new engines), and live engine objects (lazy rebuild).
pub struct MethodState {
    method: Mutex<String>,
    generation: AtomicU64,
    /// Invoked on every genuine method change so a consumer (the IBus
    /// engine's property-refresh task) can react immediately instead of
    /// waiting for the next keystroke. A plain callback, not a
    /// `tokio::sync::Notify`: this module now serves the macOS host too,
    /// and tokio is a Linux-only dependency — the IBus caller wraps its own
    /// `Notify` in the closure. `None` for backends that don't need the
    /// push (Wayland has no IBus panel to re-publish; macOS's menu follows
    /// on the next keystroke). Interior-mutable because `load` hands back
    /// an `Arc` before the consumer exists.
    change_notify: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

impl MethodState {
    /// Initialize from the method file (telex when absent/invalid).
    pub fn load() -> Arc<Self> {
        let method = method_file_path()
            .map(|p| read_method_from(&p))
            .unwrap_or_else(|| "telex".to_string());
        tracing::info!("method_sync: initial method = {method}");
        Arc::new(Self {
            method: Mutex::new(method),
            generation: AtomicU64::new(0),
            change_notify: Mutex::new(None),
        })
    }

    pub fn method(&self) -> String {
        self.method.lock().unwrap().clone()
    }

    /// One atomic load — cheap enough for the per-keystroke check.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// Register the callback invoked on each change (see the field doc).
    /// Set once by the IBus engine before its watcher starts; a later `set`
    /// that actually changes the method invokes it.
    pub fn set_change_notify(&self, notify: impl Fn() + Send + Sync + 'static) {
        *self.change_notify.lock().unwrap() = Some(Box::new(notify));
    }

    /// Adopt `method` (no-op when unchanged). The watcher calls this on file
    /// changes; a host that just wrote the method file itself calls it too, so
    /// the watcher's later read of that same write is a no-op instead of a
    /// second generation bump (which would rebuild — and wipe — a word typed
    /// in between).
    pub(crate) fn set(&self, method: String) {
        let mut current = self.method.lock().unwrap();
        if *current != method {
            tracing::info!("method_sync: method changed {} -> {}", *current, method);
            *current = method;
            self.generation.fetch_add(1, Ordering::Release);
            // Drop the method lock before notifying so the consumer can read
            // `method()` without contending on it.
            drop(current);
            if let Some(notify) = &*self.change_notify.lock().unwrap() {
                notify();
            }
        }
    }
}

/// Watch the config dir and refresh `state` when the method file changes.
/// Built on [`crate::fs_watch`], so the watch survives the config dir being
/// deleted and re-created (a plain inode watch would die silently there);
/// lives for the process lifetime — the daemon owns the engine process, so
/// there is no teardown path to plumb.
pub fn spawn_watcher(state: Arc<MethodState>) {
    let Some(path) = method_file_path() else {
        tracing::warn!("method_sync: no config dir, watcher not started");
        return;
    };
    let Some(dir) = path.parent().map(Path::to_path_buf) else {
        return;
    };
    // Any cue is a re-read cue: the atomic rename in write_method guarantees
    // a consistent read, `set` dedups no-op changes, and a `Rearmed` cue
    // must re-read anyway (the file may have changed while unwatched).
    crate::fs_watch::spawn_dir_watch("method_sync", dir, move |_cue| {
        state.set(read_method_from(&path));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_method_path(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("buttre-method-sync-{tag}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("method")
    }

    #[test]
    fn write_then_read_round_trips() {
        let path = tmp_method_path("roundtrip");
        write_method_to(&path, "vni").unwrap();
        assert_eq!(read_method_from(&path), "vni");
        write_method_to(&path, "nom").unwrap();
        assert_eq!(read_method_from(&path), "nom");
    }

    #[test]
    fn same_value_rewrite_leaves_file_untouched() {
        let path = tmp_method_path("same-value");
        write_method_to(&path, "nom").unwrap();
        let before = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        write_method_to(&path, "nom").unwrap();
        let after = std::fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(before, after, "a same-value write must not touch the file");
    }

    #[test]
    fn malformed_or_missing_falls_back_to_telex() {
        let path = tmp_method_path("malformed");
        std::fs::write(&path, "not-a-method\n").unwrap();
        assert_eq!(read_method_from(&path), "telex");
        assert_eq!(read_method_from(Path::new("/nonexistent/method")), "telex");
    }

    #[test]
    fn read_normalizes_case_and_whitespace() {
        let path = tmp_method_path("normalize");
        std::fs::write(&path, "  VNI \n").unwrap();
        assert_eq!(read_method_from(&path), "vni");
    }

    /// A throwaway custom-keyboards dir holding `{ids}.toml` stubs — the
    /// guard only stats the file, so empty stubs suffice.
    fn tmp_custom_dir(tag: &str, ids: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("buttre-method-sync-custom-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for id in ids {
            std::fs::write(dir.join(format!("{id}.toml")), "").unwrap();
        }
        dir
    }

    #[test]
    fn custom_id_round_trips_when_toml_exists() {
        let custom = tmp_custom_dir("roundtrip", &["cham"]);
        let path = tmp_method_path("custom-roundtrip");
        write_method_to(&path, "cham").unwrap();
        assert_eq!(read_method_from_in(&path, &[&custom]), "cham");
    }

    #[test]
    fn custom_id_without_toml_falls_back_to_telex() {
        let custom = tmp_custom_dir("absent", &[]);
        let path = tmp_method_path("custom-absent");
        std::fs::write(&path, "cham").unwrap();
        assert_eq!(read_method_from_in(&path, &[&custom]), "telex");
    }

    #[test]
    fn traversal_ids_are_rejected_even_if_target_exists() {
        let custom = tmp_custom_dir("traversal", &["ok"]);
        // A sibling file reachable only by escaping the custom dir.
        std::fs::write(custom.parent().unwrap().join("evil.toml"), "").unwrap();
        assert!(!is_valid_custom_id_in("../evil", &custom));
        assert!(!is_valid_custom_id_in("a/b", &custom));
        assert!(!is_valid_custom_id_in("a\\b", &custom));
        assert!(!is_valid_custom_id_in("", &custom));
        assert!(is_valid_custom_id_in("ok", &custom));
    }

    #[test]
    fn uppercase_ids_are_rejected_even_if_file_exists() {
        // Read lowercases the id, so an uppercase id could be written but
        // never read back — reject at admission for surface consistency.
        let custom = tmp_custom_dir("case", &[]);
        std::fs::write(custom.join("Cham.toml"), "").unwrap();
        assert!(!is_valid_custom_id_in("Cham", &custom));
    }

    #[test]
    fn builtins_are_engine_methods_regardless_of_custom_dir() {
        let custom = tmp_custom_dir("builtins", &[]);
        for id in KNOWN_METHODS {
            assert!(is_engine_method_in(id, &[&custom]));
        }
        assert!(!is_engine_method_in("cham", &[&custom]));
    }

    #[test]
    fn state_set_bumps_generation_only_on_change() {
        let state = MethodState {
            method: Mutex::new("telex".into()),
            generation: AtomicU64::new(0),
            change_notify: Mutex::new(None),
        };
        state.set("telex".into());
        assert_eq!(state.generation(), 0);
        state.set("vni".into());
        assert_eq!(state.generation(), 1);
        assert_eq!(state.method(), "vni");
        state.set("vni".into());
        assert_eq!(state.generation(), 1);
    }

    #[test]
    fn stop_token_defaults_to_zero_and_increments_atomically() {
        let dir = std::env::temp_dir().join("buttre-method-sync-stop-token");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("wayland-ime.stop");
        assert_eq!(read_stop_token_from(&path), 0);
        assert_eq!(write_stop_token_to(&path).unwrap(), 1);
        assert_eq!(read_stop_token_from(&path), 1);
        assert_eq!(write_stop_token_to(&path).unwrap(), 2);
        assert_eq!(read_stop_token_from(&path), 2);
    }
}
