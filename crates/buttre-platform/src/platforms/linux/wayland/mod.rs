//! Wayland-native input method via `zwp_input_method_v2` (+ v1 fallback).
//!
//! First-class IME with no IBus daemon in the path. The compositor routes
//! keys to us through an input-method keyboard grab; composition semantics
//! come from the shared [`EngineBridge`](super::engine_bridge), identical to
//! the IBus backend. Two protocol generations, one entry point:
//!
//! - `zwp_input_method_v2` (this module) — wlroots compositors (sway,
//!   Hyprland). KDE does NOT implement it, despite what one might expect.
//! - `zwp_input_method_v1` ([`v1`]) — KDE Plasma/KWin (and Weston). KWin
//!   spawns the IME itself from `kwinrc [Wayland] InputMethod=<desktop file>`
//!   and passes a privileged socket via `WAYLAND_SOCKET`; only that
//!   connection sees the global, and `connect_to_env` CONSUMES the variable —
//!   which is why [`run_engine`] connects exactly once and hands the same
//!   [`Connection`] to whichever protocol generation is present.
//!
//! ## Protocol shape (verified against sway 1.9 headless)
//!
//! - bind `zwp_input_method_manager_v2` + `wl_seat` +
//!   `zwp_virtual_keyboard_manager_v1`
//! - `get_input_method(seat)` → `Activate`/`Deactivate` (+ `ContentType`,
//!   `SurroundingText`) arrive double-buffered, applied on `Done`
//! - on activate we `grab_keyboard()`; on deactivate we release it — holding
//!   the grab outside text entry would swallow global keystrokes (and look
//!   exactly like the keylogger behavior this backend exists to avoid)
//! - keys we consume update preedit via `set_preedit_string` + `commit`
//!   (serial = count of `Done` events); keys we don't are re-injected
//!   through a `zwp_virtual_keyboard_v1` carrying the compositor's own
//!   keymap, so apps receive them untouched
//! - password fields (`ContentPurpose::Password`/`Pin`) bypass the engine
//!   entirely — nothing sensitive enters composition or learning
//!
//! ## Known v1 limitations (logged, revisit later)
//!
//! - No key repeat inside the composition (`RepeatInfo` ignored).
//! - Focus loss (Deactivate) discards an uncommitted preedit — text-input-v3
//!   has no IBus-style "commit preedit on focus change" mode.

mod candidate_panel;
mod candidate_popup;
mod candidate_render;
mod dispatch;
mod hotkeys;
mod preedit_model;
mod probe;
mod v1;

pub use probe::compositor_offers_input_method_v2;

use super::engine_bridge::EngineBridge;
use super::learning_sync::{self, LearningWiring};
use super::macro_sync;
use super::method_sync::{self, MethodState};
use anyhow::{anyhow, Result};
use buttre_core::state::macros::MacroStore;
use std::collections::HashSet;
use std::os::fd::OwnedFd;
use std::sync::{Arc, Mutex};
use wayland_client::protocol::wl_seat;
use wayland_client::{Connection, QueueHandle};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_keyboard_grab_v2, zwp_input_method_manager_v2, zwp_input_method_v2,
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1, zwp_virtual_keyboard_v1,
};
use xkbcommon::xkb;

/// The compositor lacks `zwp_input_method_v2`, or another IME already holds
/// the seat — callers fall back to IBus.
#[derive(Debug)]
pub struct Unavailable(pub String);

impl std::fmt::Display for Unavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Wayland input-method unavailable: {}", self.0)
    }
}

impl std::error::Error for Unavailable {}

/// text-input-v3 content purposes that must bypass the engine.
const PURPOSE_PASSWORD: u32 = 8;
const PURPOSE_PIN: u32 = 9;

pub(crate) struct ImeState {
    // --- globals ---
    seat: Option<wl_seat::WlSeat>,
    im_manager: Option<zwp_input_method_manager_v2::ZwpInputMethodManagerV2>,
    vk_manager: Option<zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1>,

    // --- live objects ---
    input_method: Option<zwp_input_method_v2::ZwpInputMethodV2>,
    grab: Option<zwp_input_method_keyboard_grab_v2::ZwpInputMethodKeyboardGrabV2>,
    virtual_kb: Option<zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1>,

    // --- xkb ---
    xkb_context: xkb::Context,
    xkb_state: Option<xkb::State>,
    /// Kept so the same keymap can seed the virtual keyboard.
    keymap_fd: Option<(OwnedFd, u32)>,

    // --- protocol state ---
    /// Count of `Done` events — the serial every `commit` must carry.
    serial: u32,
    active: bool,
    pending_active: bool,
    content_purpose: u32,
    pending_purpose: u32,
    unavailable: bool,
    /// Timestamp of the key being handled — stamps synthesized BackSpace
    /// events (no-preedit deletes in apps without surrounding text).
    last_key_time: u32,

    /// Keycodes whose PRESS we consumed — their release is swallowed too.
    swallowed: HashSet<u32>,
    /// Right Alt (AltGr, evdev 100) is down — tracked from its own key
    /// events, since the xkb modifier state cannot tell it from left Alt.
    right_alt_held: bool,

    // --- engine ---
    bridge: EngineBridge,
    method_state: Arc<MethodState>,
    seen_generation: u64,
    /// `Settings::enabled` mirror (`macro_sync`) — consulted per key so a
    /// toggle written to `settings.toml` (tray left-click, config window,
    /// hand-edit) silences or revives this engine directly.
    enabled: Arc<std::sync::atomic::AtomicBool>,
    /// Personal-learning handles (`learning_sync`) — consulted per key
    /// (`sync_learning`) so the "Học thông minh" toggle applies live.
    learning: LearningWiring,

    // --- composition model (see `preedit_model`) ---
    /// `Settings::use_preedit` mirror (`macro_sync` keeps it live).
    use_preedit: Arc<std::sync::atomic::AtomicBool>,
    /// The focused field reported non-empty surrounding text since it was
    /// activated — required before `delete_surrounding_text` is trusted.
    saw_surrounding: bool,
    /// Surrounding text arrived in the current (double-buffered) batch.
    pending_surrounding: bool,
    /// Composition model last pushed into the bridge (`true` = preedit).
    applied_composition: bool,
    /// Shadow of the app-side current word in no-preedit mode: converts
    /// the bridge's CHARACTER deletes into the protocol's BYTE count.
    committed_word: String,

    /// Nôm candidate list (`zwp_input_popup_surface_v2`).
    popup: candidate_popup::CandidatePopup,
    /// Needed to create popup objects from `commit_ops`; set once the
    /// event queue exists.
    qh: Option<QueueHandle<ImeState>>,
}

impl ImeState {
    fn new(
        method_state: Arc<MethodState>,
        macros: Arc<Mutex<MacroStore>>,
        strict: Arc<std::sync::atomic::AtomicBool>,
        raw_backspace: Arc<std::sync::atomic::AtomicBool>,
        enabled: Arc<std::sync::atomic::AtomicBool>,
        learning: LearningWiring,
        use_preedit: Arc<std::sync::atomic::AtomicBool>,
    ) -> Self {
        let method = method_state.method();
        let seen_generation = method_state.generation();
        let mut bridge = EngineBridge::new_with_macros(&method, macros);
        bridge.set_strict_flag(strict);
        bridge.set_raw_backspace_flag(raw_backspace);
        // Start on the persisted on/off state, not always-on.
        if !enabled.load(std::sync::atomic::Ordering::Relaxed) {
            bridge.set_enabled(false);
        }
        if learning.enabled.load(std::sync::atomic::Ordering::Relaxed) {
            bridge.set_learning(learning.store.clone(), learning.save_tx.clone());
        }
        Self {
            seat: None,
            im_manager: None,
            vk_manager: None,
            input_method: None,
            grab: None,
            virtual_kb: None,
            xkb_context: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            xkb_state: None,
            keymap_fd: None,
            serial: 0,
            active: false,
            pending_active: false,
            content_purpose: 0,
            pending_purpose: 0,
            unavailable: false,
            last_key_time: 0,
            swallowed: HashSet::new(),
            right_alt_held: false,
            bridge,
            method_state,
            seen_generation,
            enabled,
            learning,
            use_preedit,
            saw_surrounding: false,
            pending_surrounding: false,
            applied_composition: true,
            committed_word: String::new(),
            popup: candidate_popup::CandidatePopup::default(),
            qh: None,
        }
    }

    /// Apply a pending "Học thông minh" toggle — same lazy per-key check as
    /// [`Self::sync_enabled`]; no ops to commit (learning has no visual
    /// state).
    fn sync_learning(&mut self) {
        let want = self
            .learning
            .enabled
            .load(std::sync::atomic::Ordering::Relaxed);
        if self.bridge.has_learning() == want {
            return;
        }
        if want {
            self.bridge
                .set_learning(self.learning.store.clone(), self.learning.save_tx.clone());
        } else {
            self.bridge.clear_learning();
        }
        tracing::info!("Wayland engine learning_enabled={want}");
    }

    /// Apply a pending on/off change from `settings.toml` — same lazy
    /// per-key check as [`Self::sync_method`]. The returned ops clear any
    /// live preedit so a mid-word toggle never strands half a word.
    fn sync_enabled(&mut self) {
        let want = self.enabled.load(std::sync::atomic::Ordering::Relaxed);
        if self.bridge.is_enabled() != want {
            let outcome = self.bridge.set_enabled(want);
            self.commit_ops(outcome.ops);
            self.committed_word.clear();
            tracing::info!("Wayland engine enabled={want}");
        }
    }

    /// True in password/PIN fields — the engine must not see these keys.
    fn sensitive_field(&self) -> bool {
        matches!(self.content_purpose, PURPOSE_PASSWORD | PURPOSE_PIN)
    }

    /// Push the bridge's current state to the compositor and commit.
    /// input-method-v2 pending state resets after every commit, so the
    /// preedit must be re-declared each cycle it should stay visible.
    ///
    /// `commit_string` is double-buffered (a second one in the same cycle
    /// REPLACES the first), so commits are concatenated; a delete flushes the
    /// commits before it in their own cycle first (see
    /// [`Self::delete_word_chars`]).
    fn commit_ops(&mut self, ops: Vec<super::engine_bridge::ImeOp>) {
        let Some(im) = self.input_method.clone() else {
            return;
        };
        use super::engine_bridge::ImeOp;
        let mut text = String::new();
        for op in &ops {
            match op {
                ImeOp::Commit(t) => {
                    self.committed_word.push_str(t);
                    text.push_str(t);
                }
                ImeOp::DeleteSurrounding(chars) => self.delete_word_chars(*chars, &mut text),
                ImeOp::Candidates { items, cursor } => {
                    if let Some(qh) = &self.qh {
                        self.popup.show(&im, items, *cursor, qh);
                    }
                }
                ImeOp::HideCandidates => self.popup.hide(),
                ImeOp::Preedit(_) => {}
            }
        }
        if !text.is_empty() {
            im.commit_string(text);
        }
        let preedit = self.bridge.preedit();
        if !preedit.is_empty() {
            let cursor = preedit.len() as i32; // byte offset, cursor at end
            im.set_preedit_string(preedit.to_string(), cursor, cursor);
        }
        im.commit(self.serial);
    }

    /// Re-inject a key the engine didn't consume, so the app receives it.
    fn forward_key(&self, time: u32, key: u32, pressed: bool) {
        if let Some(vk) = &self.virtual_kb {
            let state = if pressed { 1 } else { 0 };
            vk.key(time, key, state);
        }
    }

    /// Apply a pending tray-side method switch (B5) — same lazy
    /// generation check as the IBus backend.
    fn sync_method(&mut self) {
        let generation = self.method_state.generation();
        if generation == self.seen_generation {
            return;
        }
        self.seen_generation = generation;
        let method = self.method_state.method();
        match self.bridge.rebuild(&method) {
            Some(outcome) => {
                self.commit_ops(outcome.ops);
                self.committed_word.clear();
                tracing::info!("Wayland engine switched to method {method}");
            }
            None => tracing::warn!("Method switch to {method} failed; keeping current"),
        }
    }
}

/// Run the Wayland-native engine: `zwp_input_method_v2` when the compositor
/// has it (wlroots), else the [`v1`] backend (KDE/KWin). Blocks for the
/// process lifetime. Returns [`Unavailable`] (as anyhow error) when NEITHER
/// protocol is present or another IME owns the seat — callers then fall back
/// to IBus.
///
/// Connects exactly once and shares the [`Connection`] across both attempts:
/// `connect_to_env` consumes KWin's `WAYLAND_SOCKET` (see module docs), so a
/// second connect would land on the unprivileged socket and always miss the
/// input-method global.
pub fn run_engine() -> Result<()> {
    let conn = Connection::connect_to_env()
        .map_err(|e| anyhow!(Unavailable(format!("no wayland display: {e}"))))?;
    match run_engine_v2(conn.clone()) {
        Err(e) if e.downcast_ref::<Unavailable>().is_some() => {
            tracing::info!("{e}; trying zwp_input_method_v1 (KDE/Weston)");
            v1::run_engine(conn)
        }
        other => other,
    }
}

/// The `zwp_input_method_v2` backend on an already-open connection.
fn run_engine_v2(conn: Connection) -> Result<()> {
    let display = conn.display();

    // NB: do NOT spawn the method watcher yet — this function may still
    // return Unavailable (compositor lacks the protocol / seat already
    // owned), and the caller then falls back to IBus which spawns its own
    // watcher. Spawning here first would leak an orphaned watcher thread +
    // inotify watch for the process lifetime. Defer until availability is
    // confirmed, just before the dispatch loop.
    let method_state = MethodState::load();
    // Loaded eagerly (unlike the method watcher below): shorthand needs no
    // deferral — an initial load has no thread/inotify handle to leak if
    // this function later returns `Unavailable`, only the watcher does.
    let macros = macro_sync::load_initial();
    let strict = macro_sync::load_initial_strict();
    let raw_backspace = macro_sync::load_initial_raw_backspace();
    let use_preedit = macro_sync::load_initial_use_preedit();
    let enabled = macro_sync::load_initial_enabled();
    // Pure loads only — the writer thread and watcher are deferred with the
    // other watchers below (same Unavailable-leak contract).
    let (learning, learning_rx) = learning_sync::load_initial();

    let mut state = ImeState::new(
        method_state.clone(),
        macros.clone(),
        strict.clone(),
        raw_backspace.clone(),
        enabled.clone(),
        learning.clone(),
        use_preedit.clone(),
    );
    let mut queue = conn.new_event_queue::<ImeState>();
    let qh: QueueHandle<ImeState> = queue.handle();
    state.qh = Some(qh.clone());
    display.get_registry(&qh, ());
    queue.roundtrip(&mut state)?;

    let (Some(im_manager), Some(seat)) = (&state.im_manager, &state.seat) else {
        return Err(anyhow!(Unavailable(
            "compositor lacks zwp_input_method_manager_v2 or wl_seat".into()
        )));
    };
    let Some(vk_manager) = &state.vk_manager else {
        return Err(anyhow!(Unavailable(
            "compositor lacks zwp_virtual_keyboard_manager_v1".into()
        )));
    };

    state.input_method = Some(im_manager.get_input_method(seat, &qh, ()));
    state.virtual_kb = Some(vk_manager.create_virtual_keyboard(seat, &qh, ()));
    queue.roundtrip(&mut state)?;

    if state.unavailable {
        return Err(anyhow!(Unavailable(
            "another input method already owns the seat".into()
        )));
    }

    // Availability confirmed — now it's safe to start the tray↔engine
    // method watcher and the shorthand/gõ tắt watcher (no IBus fallback will
    // run in this process, so neither would be orphaned by an early return).
    method_sync::spawn_watcher(method_state);
    macro_sync::spawn_watcher(macros, strict, use_preedit, enabled, raw_backspace);
    learning_sync::spawn_writer(learning_rx);
    learning_sync::spawn_watcher(&learning);
    super::spawn_wayland_lifecycle_monitors();

    tracing::info!("Wayland input method registered; waiting for text-input activation");
    loop {
        queue.blocking_dispatch(&mut state)?;
        if state.unavailable {
            return Err(anyhow!(Unavailable("input method was replaced".into())));
        }
    }
}
