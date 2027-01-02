//! Native config window for buttre — a separate PROCESS from the tray, but
//! the SAME binary (launched via `buttre --config`, mirroring the existing
//! `--ibus`/`--ime` arg-dispatch in `buttre-platform/src/main.rs`).
//!
//! The UI is `ui/config.lipos`, compiled to Rust by `lipos-build` (`build.rs`)
//! and shown by `lipos-winit` (winit 0.30 + softbuffer, CPU-rendered on every
//! OS). Isolated in its own crate so that winit-0.30 dependency never links
//! into `buttre-platform` proper — only the thin `--config` arg-dispatch arm
//! in `main.rs` calls [`run`], and that arm never coexists in the same
//! process with the tray's own winit-0.29 event loop.
//!
//! Live-sync with the resident tray process is file-watch only (no IPC): this
//! window reads `Settings::load()` on open and calls `Settings::save()`
//! (atomic) on EVERY control change (instant-apply — the "Đóng" button only
//! closes) — the tray's own directory watcher (mirroring the one already
//! wired for `learning.toml`/`macros.toml`) picks up each change and
//! re-applies it live.

use std::cell::RefCell;
use std::rc::Rc;

use buttre_core::state::learning::LearningStore;
use buttre_core::state::macros::MacroStore;
use buttre_core::state::Settings;
use lipos::prelude::*;

mod learned_adapter;
mod macro_adapter;

/// `ui/config.lipos`, compiled by `build.rs`.
mod generated {
    include!(concat!(env!("OUT_DIR"), "/lipos.rs"));
}
use generated::{ConfigWindow, LearnedWordRow, MacroRow};

/// Default text size, logical pixels: the size Slint's Fluent style used, so
/// the longest checkbox label still fits the 600 px window.
const TEXT_PX: f32 = 14.0;

/// Open `path` in the platform's default editor. Small enough to keep
/// self-contained rather than pull in a shared helper crate — sharing it
/// would mean depending on `buttre-platform` (or a new crate) for three
/// lines, and this crate deliberately stays clear of `buttre-platform`'s
/// winit-0.29 dependency chain.
fn open_in_editor(path: &std::path::Path) {
    let result = if cfg!(target_os = "windows") {
        std::process::Command::new("notepad.exe").arg(path).spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(path).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(path).spawn()
    };
    if let Err(e) = result {
        eprintln!("cannot open {}: {e:?}", path.display());
    }
}

/// Open `url` in the default browser. Windows: `explorer.exe <url>` (NOT
/// `cmd /C start`) — explorer gets the URL as a single CreateProcess argv
/// with no cmd.exe re-parse, so shell metacharacters (`&`, `|`, `^`, …) in a
/// query string can neither break it nor run a second command.
fn open_url(url: &str) {
    let result = if cfg!(target_os = "windows") {
        std::process::Command::new("explorer.exe").arg(url).spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(url).spawn()
    };
    if let Err(e) = result {
        eprintln!("cannot open {url}: {e:?}");
    }
}

/// The window's settings checkboxes, shared by the save and poll paths.
/// Clones of the window's own signals (not the window), so the callbacks
/// holding them form no reference cycle with the window.
#[derive(Clone)]
struct SettingsFields {
    autostart: Signal<bool>,
    raw_backspace: Signal<bool>,
    strict_spelling: Signal<bool>,
    learning_enabled: Signal<bool>,
    shorthand_enabled: Signal<bool>,
    use_preedit_off: Signal<bool>,
}

impl SettingsFields {
    fn of(window: &ConfigWindow) -> Self {
        Self {
            autostart: window.autostart.clone(),
            raw_backspace: window.raw_backspace.clone(),
            strict_spelling: window.strict_spelling.clone(),
            learning_enabled: window.learning_enabled.clone(),
            shorthand_enabled: window.shorthand_enabled.clone(),
            use_preedit_off: window.use_preedit_off.clone(),
        }
    }

    /// Push persisted settings onto the checkboxes. Shared by the initial
    /// open and the live-refresh poll so the two paths can never drift. A
    /// programmatic set does not fire the checkboxes' `toggled`, so this
    /// never triggers `save_settings` (no write-back loop). No method
    /// picker: kiểu gõ thuộc menu của OS hoặc tray, không thuộc cửa sổ này
    /// (ADR-0003 — "một chỗ chọn là đủ").
    fn apply(&self, settings: &Settings) {
        self.autostart.set(settings.startup);
        self.raw_backspace.set(settings.backspace_mode == "raw");
        self.strict_spelling.set(settings.strict_spelling);
        self.learning_enabled.set(settings.learning_enabled);
        self.shorthand_enabled.set(settings.shorthand);
        // Checkbox is inverted: ON = no-preedit = use_preedit false.
        self.use_preedit_off.set(!settings.use_preedit);
    }

    /// `base` with the fields this window owns taken from the checkboxes.
    fn merge_into(&self, base: Settings) -> Settings {
        Settings {
            shorthand: self.shorthand_enabled.value(),
            startup: self.autostart.value(),
            backspace_mode: if self.raw_backspace.value() {
                "raw".to_string()
            } else {
                "grapheme".to_string()
            },
            learning_enabled: self.learning_enabled.value(),
            strict_spelling: self.strict_spelling.value(),
            use_preedit: !self.use_preedit_off.value(),
            ..base
        }
    }
}

fn refresh_learned_words(rows: &Signal<ModelRc<LearnedWordRow>>) {
    let list: Vec<LearnedWordRow> = learned_adapter::load_rows()
        .iter()
        .map(|r| LearnedWordRow {
            word: r.word.clone(),
            count: r.count as i32,
        })
        .collect();
    rows.set(ModelRc::from(list));
}

fn refresh_macro_rows(rows: &Signal<ModelRc<MacroRow>>) {
    let list: Vec<MacroRow> = macro_adapter::load_rows()
        .iter()
        .map(|r| MacroRow {
            trigger: r.trigger.clone(),
            expand: r.expand.clone(),
            enabled: r.enabled,
        })
        .collect();
    rows.set(ModelRc::from(list));
}

/// Name handed to `single_instance`. Windows (named mutex) and Linux
/// (abstract socket) take a bare name; the macOS backend `flock`s a FILE at
/// that path, so a bare name resolves against the cwd — `/` when the IMKit
/// host spawns the helper, where the create fails and the window never
/// opens. Anchor it next to `settings.toml` so the lock is absolute and
/// shared by every launch regardless of cwd.
fn instance_lock_name() -> anyhow::Result<String> {
    if cfg!(target_os = "macos") {
        let settings = Settings::get_path()?;
        let dir = settings
            .parent()
            .ok_or_else(|| anyhow::anyhow!("settings path has no parent"))?;
        Ok(dir
            .join("buttre-config.lock")
            .to_string_lossy()
            .into_owned())
    } else {
        Ok("buttre-config".to_owned())
    }
}

/// If an enabled macro was just saved while the global shorthand switch was
/// off, flip `shorthand_enabled` on and return `true` so the caller persists
/// `settings.toml` — preventing the "added a macro in the Gõ tắt tab, still
/// silent because Tab 1's switch was off" trap.
fn auto_enable_shorthand_on_macro_save(
    shorthand_enabled: &Signal<bool>,
    macro_enabled: bool,
) -> bool {
    if macro_enabled && !shorthand_enabled.value() {
        shorthand_enabled.set(true);
        true
    } else {
        false
    }
}

/// Builds the window and connects every callback to the stores. Separate
/// from [`run`] so tests can drive the same window headless
/// (`lipos::testing::Harness`). `close` is what "Đóng" calls.
fn build_window(show_autostart: bool, close: impl Fn() + 'static) -> ConfigWindow {
    let settings = Settings::load();
    let window = ConfigWindow::new();
    window.show_autostart.set(show_autostart);
    // Windows reads nothing of `use_preedit`: neither the Hook nor the TSF
    // backend has a no-preedit mode. The value still round-trips through the
    // hidden property, so saving here never clears it for other platforms.
    window.show_no_preedit.set(!cfg!(target_os = "windows"));
    let fields = SettingsFields::of(&window);
    fields.apply(&settings);
    // Single-sourced from Cargo.toml — the old help_dialog.rs MessageBox had
    // this hardcoded ("0.7.7-beta") and silently went stale after every
    // release bump; `CARGO_PKG_VERSION` can never drift.
    window.version.set(env!("CARGO_PKG_VERSION").into());

    window.on_open_url(|url| open_url(&url));
    window.on_close_window(close);

    let last = Rc::new(RefCell::new(settings));
    let persist_settings: Rc<dyn Fn()> = {
        let save_fields = fields.clone();
        let last_for_save = Rc::clone(&last);
        Rc::new(move || {
            // Fields this window does NOT own — kiểu gõ, on/off (tray/menu OS,
            // ADR-0003), the transport kill switch, auto_correct — must carry the
            // CURRENT store value, not the open-time snapshot: the tray or the
            // IBus panel may have changed them while this window was open, and
            // re-saving a stale copy would silently revert that change.
            //
            // Strict read, not `load()`: a settings.toml that exists but does
            // not parse must REFUSE the save — merging widgets over the
            // defaults `load()` degrades to would rewrite the user's whole
            // file over one typo.
            let (base, prev_startup) = match Settings::read_strict() {
                Ok(Some(s)) => {
                    let prev = Some(s.startup);
                    (s, prev)
                }
                Ok(None) => (Settings::default(), None),
                Err(e) => {
                    eprintln!("không lưu cấu hình: {e:?}");
                    return;
                }
            };
            let new_settings = save_fields.merge_into(base);
            // Autostart registration is a per-OS side effect, not just a
            // settings field — apply it only when `startup` actually changed
            // (or on first materialization) so toggling shorthand/macros does
            // not unnecessarily touch OS autostart entries.
            if prev_startup != Some(new_settings.startup) {
                if let Err(e) = buttre_autostart::set_enabled(new_settings.startup) {
                    eprintln!("autostart set_enabled failed: {e:?}");
                }
            }
            match new_settings.save() {
                Ok(()) => {
                    *last_for_save.borrow_mut() = new_settings;
                }
                Err(e) => eprintln!("failed to save settings.toml: {e:?}"),
            }
        })
    };
    window.on_save_settings({
        let persist = Rc::clone(&persist_settings);
        move || persist()
    });

    // Live-refresh: while this window is open, follow external settings.toml
    // changes (the tray menu, or an IBus-panel switch the tray relays into the
    // file) so the widgets never go stale against the resident tray. The
    // `.lipos` Timer raises `poll` every second on the UI thread. The PartialEq
    // guard leaves an unsaved in-progress edit untouched: until it auto-saves,
    // disk still equals the last applied snapshot.
    let last_for_poll = Rc::clone(&last);
    window.on_poll(move || {
        let disk = Settings::load();
        if disk != *last_for_poll.borrow() {
            fields.apply(&disk);
            *last_for_poll.borrow_mut() = disk;
        }
    });

    // ── Từ đã học ─────────────────────────────────────────────────────────
    refresh_learned_words(&window.learned_words);
    let rows = window.learned_words.clone();
    window.on_delete_learned_word(move |word| {
        if let Err(e) = learned_adapter::delete_word(&word) {
            eprintln!("failed to delete learned word: {e:?}");
        }
        refresh_learned_words(&rows);
    });
    let rows = window.learned_words.clone();
    window.on_clear_learned_words(move || {
        if let Err(e) = learned_adapter::clear_all() {
            eprintln!("failed to clear learned words: {e:?}");
        }
        refresh_learned_words(&rows);
    });
    window.on_open_learning_file(|| {
        if let Ok(path) = LearningStore::get_path() {
            open_in_editor(&path);
        }
    });

    // ── Gõ tắt ────────────────────────────────────────────────────────────
    refresh_macro_rows(&window.macro_rows);
    let (rows, message, is_error, shorthand_for_macro) = (
        window.macro_rows.clone(),
        window.macro_form_message.clone(),
        window.macro_form_is_error.clone(),
        window.shorthand_enabled.clone(),
    );
    let persist_for_macro = Rc::clone(&persist_settings);
    window.on_save_macro(move |old_trigger, new_trigger, expand, enabled| {
        let result = if old_trigger.is_empty() {
            macro_adapter::add(&new_trigger, &expand, enabled)
        } else {
            macro_adapter::edit(&old_trigger, &new_trigger, &expand, enabled)
        };
        match result {
            Ok(warning) => {
                is_error.set(false);
                message.set(warning.map(|w| w.0).unwrap_or_default());
                refresh_macro_rows(&rows);
                if auto_enable_shorthand_on_macro_save(&shorthand_for_macro, enabled) {
                    persist_for_macro();
                }
                true
            }
            Err(e) => {
                is_error.set(true);
                message.set(e.0);
                false
            }
        }
    });
    let rows = window.macro_rows.clone();
    window.on_delete_macro(move |trigger| {
        if let Err(e) = macro_adapter::delete(&trigger) {
            eprintln!("failed to delete macro: {e:?}");
        }
        refresh_macro_rows(&rows);
    });
    window.on_open_macros_file(|| {
        if let Ok(path) = MacroStore::get_path() {
            open_in_editor(&path);
        }
    });
    window
}

/// Entry point called by `buttre-platform`'s `--config` arg-dispatch arm.
/// Blocks until the window is closed (Lipos owns this process's event loop
/// for its lifetime) — the caller must invoke this BEFORE any tray/hook
/// setup, never after, since the two event loops can never coexist.
///
/// # Arguments
/// * `show_autostart` - `false` trên nền tảng OS-sở-hữu (ADR-0003): ở đó
///   entry autostart chỉ thoát im lặng, nên checkbox bị ẩn thay vì nói dối.
///   Chỉ `main.rs` (nơi biết `MethodOwner`) quyết định được giá trị này —
///   crate này cố ý không phụ thuộc `buttre-platform`.
pub fn run(show_autostart: bool) -> anyhow::Result<()> {
    // Single-instance: a second `buttre --config` invocation (e.g. the user
    // clicks "Cấu hình…" twice) should not open a second window. There is no
    // cross-process "focus the existing window" primitive without extra
    // IPC, so the simpler, honest behavior is: exit immediately, leaving the
    // first window as-is.
    let instance = single_instance::SingleInstance::new(&instance_lock_name()?)
        .map_err(|e| anyhow::anyhow!("single-instance lock failed: {e}"))?;
    if !instance.is_single() {
        return Ok(());
    }

    // Centred on its monitor once the first frame gives its real size
    // (winit physical coordinates only; no-op on Wayland).
    lipos_winit::Window::new("buttre", (600, 420))
        .min_size((460, 360))
        .centered(true)
        .run_app(move |renderer| {
            // "Đóng": every setting already saved itself on change, so
            // closing is the button's only job. The handle exists once the
            // app does, so the window's callback forwards to it.
            let close: Callback<()> = Callback::new();
            let on_close = close.clone();
            let window = build_window(show_autostart, move || on_close.call(()));
            let mut app = App::new(window, renderer);
            app.set_font_size(TEXT_PX);
            let handle = app.close_handle();
            close.set(move |()| handle.close());
            app
        })
        .map_err(|e| anyhow::anyhow!("config window: {e}"))?;
    // `instance` lives until here: the lock is held while the window is open.
    drop(instance);
    Ok(())
}

#[cfg(test)]
mod tests;
