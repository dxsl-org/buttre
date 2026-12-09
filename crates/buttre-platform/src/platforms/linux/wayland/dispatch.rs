//! Wayland event dispatch for the input-method backend.
//!
//! Key-routing contract (mirrors the IBus adapter, semantics from
//! `EngineBridge`): presses we consume are remembered in `swallowed` so
//! their releases are consumed too; everything else is re-injected through
//! the virtual keyboard. Commits are requested on the same connection
//! BEFORE a forwarded separator key, so the committed word always lands
//! first in the app.

use super::super::engine_bridge::{
    is_break_keysym, is_modifier_keysym, is_shortcut_modifier_keysym, keysym_to_char,
};
use super::candidate_render::PAGE_SIZE as CANDIDATE_PAGE_SIZE;
use super::ImeState;
use crate::shared::us_keys;
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_keyboard_grab_v2, zwp_input_method_manager_v2, zwp_input_method_v2,
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1, zwp_virtual_keyboard_v1,
};
use xkbcommon::xkb;

impl Dispatch<wl_registry::WlRegistry, ()> for ImeState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_seat" => {
                    state.seat =
                        Some(registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(4), qh, ()));
                }
                "zwp_input_method_manager_v2" => {
                    state.im_manager = Some(
                        registry
                            .bind::<zwp_input_method_manager_v2::ZwpInputMethodManagerV2, _, _>(
                                name,
                                1,
                                qh,
                                (),
                            ),
                    );
                }
                "zwp_virtual_keyboard_manager_v1" => {
                    state.vk_manager = Some(registry.bind::<
                        zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1, _, _,
                    >(name, 1, qh, ()));
                }
                other => {
                    state.popup.bind_global(registry, name, other, version, qh);
                }
            }
        }
    }
}

impl Dispatch<zwp_input_method_v2::ZwpInputMethodV2, ()> for ImeState {
    fn event(
        state: &mut Self,
        _im: &zwp_input_method_v2::ZwpInputMethodV2,
        event: zwp_input_method_v2::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use zwp_input_method_v2::Event;
        match event {
            // Activation state is double-buffered — applied on Done. A new
            // activation is a new field: its surrounding-text proof and the
            // no-preedit word shadow start over.
            Event::Activate => {
                state.pending_active = true;
                state.saw_surrounding = false;
                state.committed_word.clear();
            }
            Event::Deactivate => state.pending_active = false,
            Event::ContentType { purpose, .. } => {
                state.pending_purpose = match purpose {
                    WEnum::Value(p) => p as u32,
                    WEnum::Unknown(u) => u,
                };
            }
            // Only "the field reports real text" matters (see `preedit_model`);
            // an empty string proves nothing.
            Event::SurroundingText { text, .. } => state.pending_surrounding = !text.is_empty(),
            Event::TextChangeCause { .. } => {}
            Event::Done => {
                state.serial = state.serial.wrapping_add(1);
                state.content_purpose = state.pending_purpose;
                state.saw_surrounding |= std::mem::take(&mut state.pending_surrounding);
                if state.pending_active && !state.active {
                    state.active = true;
                    // Grab ONLY while a text input is active — holding it
                    // outside text entry would swallow global keystrokes.
                    if let Some(im) = &state.input_method {
                        state.grab = Some(im.grab_keyboard(qh, ()));
                    }
                    tracing::debug!("text input activated (serial {})", state.serial);
                } else if !state.pending_active && state.active {
                    state.active = false;
                    if let Some(grab) = state.grab.take() {
                        grab.release();
                    }
                    // Focus left: text-input-v3 has no commit-on-focus-loss
                    // mode — an uncommitted preedit is discarded (known v1
                    // limitation, see module docs).
                    state.bridge.discard();
                    state.popup.hide();
                    state.swallowed.clear();
                    state.committed_word.clear();
                    tracing::debug!("text input deactivated");
                }
            }
            Event::Unavailable => {
                tracing::warn!("input method unavailable: another IME owns the seat");
                state.unavailable = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<zwp_input_method_keyboard_grab_v2::ZwpInputMethodKeyboardGrabV2, ()> for ImeState {
    fn event(
        state: &mut Self,
        _grab: &zwp_input_method_keyboard_grab_v2::ZwpInputMethodKeyboardGrabV2,
        event: zwp_input_method_keyboard_grab_v2::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        use zwp_input_method_keyboard_grab_v2::Event;
        match event {
            Event::Keymap { format, fd, size } => {
                // Seed the virtual keyboard with the compositor's OWN keymap
                // so forwarded keycodes mean exactly what the user typed.
                if let Some(vk) = &state.virtual_kb {
                    use std::os::fd::AsFd;
                    let format_raw = match format {
                        WEnum::Value(f) => f as u32,
                        WEnum::Unknown(u) => u,
                    };
                    vk.keymap(format_raw, fd.as_fd(), size);
                }
                // xkbcommon consumes an OwnedFd — duplicate to keep ours.
                match fd.try_clone() {
                    Ok(dup) => {
                        let keymap = unsafe {
                            xkb::Keymap::new_from_fd(
                                &state.xkb_context,
                                dup,
                                size as usize,
                                xkb::KEYMAP_FORMAT_TEXT_V1,
                                xkb::KEYMAP_COMPILE_NO_FLAGS,
                            )
                        };
                        match keymap {
                            Ok(Some(keymap)) => {
                                state.xkb_state = Some(xkb::State::new(&keymap));
                                tracing::debug!("keymap loaded ({size} bytes)");
                            }
                            Ok(None) => tracing::warn!("keymap compile failed (invalid keymap)"),
                            Err(e) => tracing::warn!("keymap read failed: {e}"),
                        }
                    }
                    Err(e) => tracing::warn!("keymap fd dup failed: {e}"),
                }
                state.keymap_fd = Some((fd, size));
            }
            Event::Key {
                time,
                key,
                state: key_state,
                ..
            } => {
                let pressed = matches!(
                    key_state,
                    WEnum::Value(wayland_client::protocol::wl_keyboard::KeyState::Pressed)
                );
                state.handle_key(time, key, pressed);
            }
            Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                if let Some(xkb_state) = &mut state.xkb_state {
                    xkb_state.update_mask(mods_depressed, mods_latched, mods_locked, 0, 0, group);
                }
                // Mirror modifiers to the virtual keyboard so forwarded keys
                // carry the right state (Ctrl+C must stay Ctrl+C).
                if let Some(vk) = &state.virtual_kb {
                    vk.modifiers(mods_depressed, mods_latched, mods_locked, group);
                }
            }
            Event::RepeatInfo { .. } => {
                // v1 limitation: no key repeat inside the composition.
            }
            _ => {}
        }
    }
}

impl ImeState {
    /// Route one key event: engine-consumed keys update the composition,
    /// everything else is re-injected via the virtual keyboard.
    fn handle_key(&mut self, time: u32, key: u32, pressed: bool) {
        if key == KEY_RIGHTALT {
            self.right_alt_held = pressed;
        }
        if !pressed {
            if self.swallowed.remove(&key) {
                return; // we consumed the press — consume the release
            }
            self.forward_key(time, key, false);
            return;
        }

        self.last_key_time = time;
        self.sync_method();
        // AFTER the method sync: a successful rebuild re-enables the bridge,
        // and the settings store must win that disagreement.
        self.sync_enabled();
        self.sync_learning();
        self.sync_use_preedit();

        let Some(keysym) = self
            .xkb_state
            .as_ref()
            .map(|s| s.key_get_one_sym(xkb::Keycode::new(key + 8)).raw())
        else {
            self.forward_key(time, key, true);
            return;
        };

        // Password/PIN fields bypass the engine entirely.
        if self.sensitive_field() {
            self.forward_key(time, key, true);
            return;
        }

        let mod_on = |name: &str| {
            self.xkb_state
                .as_ref()
                .is_some_and(|s| s.mod_name_is_active(name, xkb::STATE_MODS_EFFECTIVE))
        };
        let (ctrl, shift) = (mod_on(xkb::MOD_NAME_CTRL), mod_on(xkb::MOD_NAME_SHIFT));
        let (alt, logo) = (mod_on(xkb::MOD_NAME_ALT), mod_on(xkb::MOD_NAME_LOGO));

        // buttre's own chords: commit the pending word, run the chord, and
        // keep the key from the app (as the tray's global grab would).
        if let Some(action) = super::hotkeys::chord_for(key, ctrl, shift, alt || logo) {
            let outcome = self.bridge.flush_pending();
            self.commit_ops(outcome.ops);
            self.committed_word.clear();
            self.run_chord(action);
            self.swallowed.insert(key);
            return;
        }

        // AltGr layer (Khmer NiDA levels 3/4), resolved from the physical
        // key: the keysym depends on the OS layout. A key without a glyph
        // falls through to the ordinary Alt-combo handling below.
        if self.right_alt_held && !ctrl && !logo {
            if let Some(outcome) =
                us_keys::evdev_us_key(key).and_then(|us_key| self.bridge.altgr_key(us_key, shift))
            {
                self.commit_ops(outcome.ops);
                self.committed_word.clear();
                self.swallowed.insert(key);
                return;
            }
        }

        // Shortcuts — and the bare Ctrl/Alt/Super press itself, which the xkb
        // state does not reflect until the Modifiers event that follows it:
        // commit the pending word, then let the key through.
        if ctrl || alt || logo || is_shortcut_modifier_keysym(keysym) {
            let outcome = self.bridge.flush_pending();
            self.commit_ops(outcome.ops);
            self.committed_word.clear();
            self.forward_key(time, key, true);
            return;
        }

        if is_modifier_keysym(keysym) {
            self.forward_key(time, key, true);
            return;
        }

        // Nôm list open: selection/cancel keys belong to it, BEFORE the
        // break-keysym flush — same contract as the IBus and v1 backends.
        // Space picks the first candidate, 1–9 pick by number; the list
        // itself is drawn by `candidate_popup` where the compositor supports it.
        if let Some(outcome) = self.bridge.candidate_key(keysym, CANDIDATE_PAGE_SIZE) {
            self.commit_ops(outcome.ops);
            self.swallowed.insert(key);
            return;
        }

        if is_break_keysym(keysym) {
            let outcome = self.bridge.flush_pending();
            self.commit_ops(outcome.ops);
            // Word boundary: the shadow only ever describes the CURRENT word.
            self.committed_word.clear();
            self.forward_key(time, key, true);
            return;
        }

        let Some(ch) = keysym_to_char(keysym) else {
            self.forward_key(time, key, true);
            return;
        };

        let outcome = if ch == '\x08' {
            self.bridge.backspace()
        } else {
            self.bridge.process_char(ch)
        };
        // Commit BEFORE any forward — same connection, so the compositor
        // applies the committed word ahead of the re-injected key.
        self.commit_ops(outcome.ops);
        if outcome.handled {
            self.swallowed.insert(key);
        } else {
            self.track_forwarded_char(ch);
            self.forward_key(time, key, true);
        }
    }
}

/// evdev `KEY_RIGHTALT`: held = AltGr, whether the OS layout maps it to
/// Alt_R (US) or ISO_Level3_Shift.
const KEY_RIGHTALT: u32 = 100;

// Interfaces with no events we care about.
wayland_client::delegate_noop!(ImeState: ignore wl_seat::WlSeat);
wayland_client::delegate_noop!(ImeState: ignore zwp_input_method_manager_v2::ZwpInputMethodManagerV2);
wayland_client::delegate_noop!(ImeState: ignore zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1);
wayland_client::delegate_noop!(ImeState: ignore zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1);
