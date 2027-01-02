//! Shorthand/gõ tắt store load + live reload for the Linux engine processes
//! (`buttre --ibus`, `buttre --ime`). Mirrors [`super::method_sync`]'s shape:
//! the tray/config window write `macros.toml` and `settings.toml`'s
//! `shorthand` flag from a SEPARATE process, so the daemon-spawned engine
//! needs its own background watcher to pick up either change.
//!
//! **Content-swap model** (phase-02 architecture): the store handle
//! (`Arc<Mutex<MacroStore>>`) is attached to every `Keyboard` ONCE, at
//! `EngineBridge` construction, and never detached. Enable/disable and
//! hand-edits are applied by swapping the store's CONTENTS in place —
//! [`reload`] — never by attach/detach: a disabled/empty store makes every
//! macro lookup miss, which is byte-identical to shorthand being off. This
//! is simpler than the tray's set/clear pattern because the composition seam
//! (Phase 1) caches nothing that needs clearing.
//!
//! `MacroStore::get_path` and `Settings::get_path` both resolve under
//! `dirs::data_dir()/buttre` today, so the two watch targets currently
//! coincide — but they are looked up and deduplicated independently here so
//! this keeps working if that ever diverges.

use buttre_core::keyboard::BackspaceMode;
use buttre_core::state::macros::MacroStore;
use buttre_core::state::Settings;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Build the initial store for engine-process startup, gated on
/// `Settings::shorthand`. `Settings::load` never fails (it degrades to
/// `Settings::default()`, i.e. `shorthand = true`, and if `macros.toml` is
/// absent or unreadable, `MacroStore::load_gated` degrades to an empty store),
/// so this can't crash the daemon-spawned process even when its environment
/// can't resolve the data directory.
pub fn load_initial() -> Arc<Mutex<MacroStore>> {
    let shorthand = Settings::load().shorthand;
    tracing::info!("macro_sync: initial shorthand = {shorthand}");
    Arc::new(Mutex::new(MacroStore::load_gated(shorthand)))
}

/// Build the initial `Settings::strict_spelling` mirror for engine-process
/// startup — injected into every `EngineBridge` (`set_strict_flag`) and kept
/// current by the same watcher that reloads the macro store (both flags live
/// in `settings.toml`, one re-read serves both).
pub fn load_initial_strict() -> Arc<AtomicBool> {
    let strict = Settings::load().strict_spelling;
    tracing::info!("macro_sync: initial strict_spelling = {strict}");
    Arc::new(AtomicBool::new(strict))
}

/// Build the initial `Settings::use_preedit` mirror for engine-process startup
/// — rides the SAME `settings.toml` watcher as `strict_spelling` (one re-read
/// serves shorthand + strict + use_preedit). The IBus engine consults it per
/// keystroke to decide the preedit vs commit-as-you-go model.
pub fn load_initial_use_preedit() -> Arc<AtomicBool> {
    let use_preedit = Settings::load().use_preedit;
    tracing::info!("macro_sync: initial use_preedit = {use_preedit}");
    Arc::new(AtomicBool::new(use_preedit))
}

/// `Settings::backspace_mode` as the bool the engines consume (`"raw"` →
/// `true`; every other value is the grapheme default, same parse as
/// `BackspaceMode::from_settings_str`).
fn raw_backspace(settings: &Settings) -> bool {
    BackspaceMode::from_settings_str(&settings.backspace_mode) == BackspaceMode::Raw
}

/// Build the initial raw-backspace mirror for engine-process startup —
/// injected into every `EngineBridge` (`set_raw_backspace_flag`) and kept
/// current by the same `settings.toml` watcher.
pub fn load_initial_raw_backspace() -> Arc<AtomicBool> {
    let raw = raw_backspace(&Settings::load());
    tracing::info!("macro_sync: initial raw_backspace = {raw}");
    Arc::new(AtomicBool::new(raw))
}

/// `Settings::enabled` as the ENGINE processes must read it, with the
/// fresh-install nuance `Settings::default()` cannot express:
///
/// - **No `settings.toml` at all** = the user has never made an on/off
///   choice — but keys only reach this engine because they DID select
///   buttre as an OS input source, and picking an input source is intent
///   to type with it (the same command rule the tray menu and hotkeys
///   follow, ADR-0003). An engine that stays silent out of the box reads
///   as broken, and on OS-owned platforms there is no tray to turn it on.
///   `Settings::default().enabled = false` stays correct where it applies:
///   the Windows tray/hook, which would otherwise start rewriting
///   keystrokes right after install with no user act at all.
/// - **File present** = read verbatim: an explicit `enabled = false`
///   (English radio, config window, hand-edit) sticks. The panel's radio
///   writes materialize the file, so the fresh-install rule applies at
///   most until the first explicit choice.
fn effective_enabled() -> bool {
    match Settings::get_path() {
        Ok(path) if !path.exists() => true,
        _ => Settings::load().enabled,
    }
}

/// Build the initial `Settings::enabled` mirror for engine-process startup —
/// the engine owns its own on/off. Consulted per keystroke by every engine
/// (`sync_enabled`) so a toggle written to `settings.toml` from ANY process
/// — tray left-click on Wayland, a hand-edit on IBus, the panel's English
/// radio via the engine itself — silences or revives typing without a tray
/// relaying it.
pub fn load_initial_enabled() -> Arc<AtomicBool> {
    let enabled = effective_enabled();
    tracing::info!("macro_sync: initial enabled = {enabled}");
    Arc::new(AtomicBool::new(enabled))
}

/// Re-read `settings.toml` and swap `store`'s contents + refresh the flag
/// mirrors to match — the single reload spelling both watch callbacks below
/// share.
fn reload(
    store: &Arc<Mutex<MacroStore>>,
    strict: &Arc<AtomicBool>,
    use_preedit: &Arc<AtomicBool>,
    enabled: &Arc<AtomicBool>,
    raw_backspace_flag: &Arc<AtomicBool>,
) {
    let settings = Settings::load();
    *store.lock().unwrap_or_else(|e| e.into_inner()) = MacroStore::load_gated(settings.shorthand);
    strict.store(settings.strict_spelling, Ordering::Relaxed);
    use_preedit.store(settings.use_preedit, Ordering::Relaxed);
    raw_backspace_flag.store(raw_backspace(&settings), Ordering::Relaxed);
    // Same fresh-install rule as startup: this reload also fires for
    // neighbor writes (macros.toml) while settings.toml may still not
    // exist, and that must not silence a fresh engine.
    let enabled_now = effective_enabled();
    enabled.store(enabled_now, Ordering::Relaxed);
    tracing::info!(
        "macro_sync: reloaded (shorthand={}, strict_spelling={}, use_preedit={}, backspace_mode={}, enabled={enabled_now})",
        settings.shorthand,
        settings.strict_spelling,
        settings.use_preedit,
        settings.backspace_mode,
    );
}

/// Collect the (deduplicated) directories that hold `macros.toml` and
/// `settings.toml`. Both getters create their directory as a side effect of
/// resolving it, so nothing else needs to `create_dir_all` here.
fn watch_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    match MacroStore::get_path() {
        Ok(path) => push_parent(&mut dirs, path),
        Err(e) => tracing::warn!("macro_sync: macros.toml path unresolved: {e}"),
    }
    match Settings::get_path() {
        Ok(path) => push_parent(&mut dirs, path),
        Err(e) => tracing::warn!("macro_sync: settings.toml path unresolved: {e}"),
    }
    dirs
}

fn push_parent(dirs: &mut Vec<PathBuf>, path: PathBuf) {
    if let Some(dir) = path.parent() {
        let dir = dir.to_path_buf();
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
}

/// Watch `macros.toml`'s and `settings.toml`'s directories, reloading
/// `store` in place whenever either changes. Built on [`crate::fs_watch`]
/// (one re-arming watch per deduplicated directory), so the watch survives
/// the data dir being deleted and re-created; lives for the process lifetime
/// — the daemon/compositor owns the engine process, so there is no teardown
/// path to plumb (mirrors `method_sync::spawn_watcher`).
pub fn spawn_watcher(
    store: Arc<Mutex<MacroStore>>,
    strict: Arc<AtomicBool>,
    use_preedit: Arc<AtomicBool>,
    enabled: Arc<AtomicBool>,
    raw_backspace_flag: Arc<AtomicBool>,
) {
    let dirs = watch_dirs();
    if dirs.is_empty() {
        tracing::warn!("macro_sync: no watchable directory found, watcher not started");
        return;
    }

    for dir in dirs {
        let store = store.clone();
        let strict = strict.clone();
        let use_preedit = use_preedit.clone();
        let enabled = enabled.clone();
        let raw_backspace_flag = raw_backspace_flag.clone();
        crate::fs_watch::spawn_dir_watch("macro_sync", dir, move |cue| {
            // The watched dirs also hold unrelated state (method file,
            // learning.toml), so filter to the two files that feed the
            // store — an unfiltered reload would re-read both files on
            // every neighbor write. A re-armed watch reloads
            // unconditionally: either file may have changed while the
            // directory was unwatched.
            let relevant = match cue {
                crate::fs_watch::WatchCue::Rearmed => true,
                crate::fs_watch::WatchCue::Event(event) => event.paths.iter().any(|p| {
                    matches!(
                        p.file_name().and_then(|n| n.to_str()),
                        Some("macros.toml") | Some("settings.toml")
                    )
                }),
            };
            if relevant {
                reload(&store, &strict, &use_preedit, &enabled, &raw_backspace_flag);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_parent_dedupes_identical_directories() {
        let mut dirs = Vec::new();
        push_parent(&mut dirs, PathBuf::from("/a/buttre/macros.toml"));
        push_parent(&mut dirs, PathBuf::from("/a/buttre/settings.toml"));
        assert_eq!(dirs, vec![PathBuf::from("/a/buttre")]);
    }

    #[test]
    fn push_parent_keeps_distinct_directories() {
        let mut dirs = Vec::new();
        push_parent(&mut dirs, PathBuf::from("/a/macros.toml"));
        push_parent(&mut dirs, PathBuf::from("/b/settings.toml"));
        assert_eq!(dirs, vec![PathBuf::from("/a"), PathBuf::from("/b")]);
    }

    #[test]
    fn load_initial_never_panics() {
        // Smoke test mirroring `MacroStore::load`'s own test: the real
        // environment's dirs may or may not resolve, but this must never
        // panic — same guarantee `Settings::load`/`MacroStore::load` give.
        let store = load_initial();
        let _ = store.lock().unwrap().is_empty();
    }
}
