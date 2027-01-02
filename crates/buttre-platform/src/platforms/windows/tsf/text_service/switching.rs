// SPDX-License-Identifier: GPL-3.0-only
//! Turning buttre on/off and switching input methods from inside the single
//! `buttre Vietnamese` text service (`ADR-0006`).
//!
//! - `Ctrl+Shift+Space` toggles buttre on/off (matches Hook tray & Linux).
//! - `` Ctrl+Shift+` `` or `Ctrl+Shift+0` explicitly turns buttre OFF while
//!   keeping `buttre Vietnamese` active so keys pass straight through.
//! - `Ctrl+Shift+1…9` (and `Ctrl+Shift+F1…F3` for Telex/VNI/Chữ Nôm) selects
//!   the Nth available method (`1` Telex, `2` VNI, `3` Chữ Nôm, `4…9` custom
//!   TOML keyboards in `method_items()` order) and turns buttre ON — without
//!   requiring Admin registration or extra Windows keyboard profiles.
//!
//! Both on/off (`GUID_COMPARTMENT_BUTTRE_ENABLED`) and active method
//! (`GUID_COMPARTMENT_BUTTRE_METHOD`) live in TSF GLOBAL compartments (`VT_I4`)
//! brokered by `ctfmon.exe`, so switching in one app updates every other open
//! app (32-bit, 64-bit, elevated, UWP/AppContainer) immediately via
//! `ITfCompartmentEventSink::OnChange`. Changes are also persisted best-effort
//! to `settings.toml` so future sessions and Hook mode inherit them.

use std::path::Path;

use windows::core::{Result, GUID};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::TextServices::*;

/// Global compartment holding buttre's on/off state (`VT_I4`: 1 on, 0 off;
/// empty = never set = on).
pub const GUID_COMPARTMENT_BUTTRE_ENABLED: GUID =
    GUID::from_u128(0x6f1d2c57_8a3e_4b0c_9d41_2e7b5a90c3f8);

/// Global compartment holding the active method id as a non-zero 32-bit FNV-1a
/// hash (`VT_I4`). Global compartments in Windows TSF only accept `VT_I4`;
/// `0` / empty means not yet seeded in this session (seed from `settings.toml`).
pub const GUID_COMPARTMENT_BUTTRE_METHOD: GUID =
    GUID::from_u128(0x7a2e3d68_9b4f_4c1d_8e52_3f8c6b01d4a9);

/// What a `Ctrl+Shift+<key>` chord asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchCommand {
    /// `Ctrl+Shift+Space`: toggle on/off.
    Toggle,
    /// `` Ctrl+Shift+` `` or `Ctrl+Shift+0`: explicitly turn off.
    TurnOff,
    /// `Ctrl+Shift+N` (`N` in 1..=9) or `Ctrl+Shift+F1…F3`: select Nth method
    /// (1-based) and turn on.
    SelectSlot(usize),
}

/// The switch command for a key with its modifiers, if it is one. Alt must
/// be up: `Ctrl+Alt+Shift+<key>` stays the application's (and AltGr is
/// Ctrl+Alt on many layouts).
pub fn switch_command(vkey: u16, ctrl: bool, shift: bool, alt: bool) -> Option<SwitchCommand> {
    if !ctrl || !shift || alt {
        return None;
    }
    match vkey {
        // VK_SPACE: unified toggle chord matching Hook tray & Linux.
        0x20 => Some(SwitchCommand::Toggle),
        // '0' or VK_OEM_3 (`` ` `` left of `1`, since Windows intercepts Ctrl+Shift+0).
        0x30 | 0xC0 => Some(SwitchCommand::TurnOff),
        // '1'..='9'
        0x31..=0x39 => Some(SwitchCommand::SelectSlot(usize::from(vkey - 0x30))),
        // VK_F1..=VK_F3 (Telex, VNI, Chữ Nôm — matches `buttre-core::hotkey::chords`).
        0x70..=0x72 => Some(SwitchCommand::SelectSlot(usize::from(vkey - 0x70 + 1))),
        _ => None,
    }
}

/// Deterministic non-zero 32-bit FNV-1a hash of a `method_id`, suitable for
/// storing in a `VT_I4` TSF Global Compartment (`0` is reserved for "unset").
pub fn method_hash(method_id: &str) -> i32 {
    const OFFSET: u32 = 0x811c_9dc5;
    const PRIME: u32 = 0x0100_0193;
    let hash = method_id.bytes().fold(OFFSET, |acc, byte| {
        (acc ^ u32::from(byte)).wrapping_mul(PRIME)
    });
    let signed = hash as i32;
    if signed == 0 {
        1
    } else {
        signed
    }
}

/// Every real input method `(id, display_name)` from `dirs` (excluding the
/// legacy `"english"` passthrough entry, which is on/off rather than a method).
pub fn available_methods_in<P: AsRef<Path>>(dirs: &[P]) -> Vec<(String, String)> {
    crate::shared::method_menu::method_items_in(dirs)
        .into_iter()
        .filter(|(id, _)| id != "english")
        .collect()
}

/// Every real input method `(id, display_name)` installed on this machine.
pub fn available_methods() -> Vec<(String, String)> {
    crate::shared::method_menu::method_items()
        .into_iter()
        .filter(|(id, _)| id != "english")
        .collect()
}

/// Resolve a compartment `method_hash` back to its `method_id` among `methods`.
pub fn method_for_hash_in(hash: i32, methods: &[(String, String)]) -> Option<String> {
    if hash == 0 {
        return None;
    }
    methods
        .iter()
        .find(|(id, _)| method_hash(id) == hash)
        .map(|(id, _)| id.clone())
}

/// The method `Ctrl+Shift+n` selects (1-based) among `methods`.
pub fn method_for_slot_in(methods: &[(String, String)], n: usize) -> Option<&(String, String)> {
    n.checked_sub(1).and_then(|index| methods.get(index))
}

/// Display name for `method_id` from `available_methods()`, with safe fallback.
pub fn display_name_for(method_id: &str) -> String {
    available_methods()
        .into_iter()
        .find(|(id, _)| id == method_id)
        .map(|(_, name)| name)
        .unwrap_or_else(|| match method_id {
            "telex" => "Telex".to_string(),
            "vni" => "VNI".to_string(),
            "nom" => "Chữ Nôm".to_string(),
            other => other.to_string(),
        })
}

/// Is buttre on? An unset compartment means on (fresh session).
pub fn read_enabled(thread_mgr: &ITfThreadMgr) -> bool {
    // SAFETY: plain COM calls on the thread manager TSF gave us; the VARIANT
    // union is only read after its type tag is checked.
    unsafe {
        let Ok(value) = enabled_compartment(thread_mgr).and_then(|c| c.GetValue()) else {
            return true;
        };
        let inner = &value.Anonymous.Anonymous;
        !(inner.vt == VT_I4 && inner.Anonymous.lVal == 0)
    }
}

/// Turn buttre on or off for the whole session.
pub fn write_enabled(thread_mgr: &ITfThreadMgr, client_id: u32, on: bool) -> Result<()> {
    let value = VARIANT::from(i32::from(on));
    // SAFETY: plain COM calls; `client_id` is the id TSF handed us at Activate.
    unsafe { enabled_compartment(thread_mgr)?.SetValue(client_id, &value) }
}

/// The global on/off compartment itself, for reading, writing and advising.
pub fn enabled_compartment(thread_mgr: &ITfThreadMgr) -> Result<ITfCompartment> {
    // SAFETY: plain COM calls on a live thread manager.
    unsafe {
        thread_mgr
            .GetGlobalCompartment()?
            .GetCompartment(&GUID_COMPARTMENT_BUTTRE_ENABLED)
    }
}

/// The global active-method compartment, for reading, writing and advising.
pub fn method_compartment(thread_mgr: &ITfThreadMgr) -> Result<ITfCompartment> {
    // SAFETY: plain COM calls on a live thread manager.
    unsafe {
        thread_mgr
            .GetGlobalCompartment()?
            .GetCompartment(&GUID_COMPARTMENT_BUTTRE_METHOD)
    }
}

/// Read the session-wide active method id from the global compartment, if set
/// and recognized among the currently installed methods.
pub fn read_method(thread_mgr: &ITfThreadMgr) -> Option<String> {
    // SAFETY: plain COM calls on the live thread manager; VARIANT tag checked
    // before reading `lVal`.
    let hash = unsafe {
        let value = method_compartment(thread_mgr).ok()?.GetValue().ok()?;
        let inner = &value.Anonymous.Anonymous;
        if inner.vt != VT_I4 {
            return None;
        }
        inner.Anonymous.lVal
    };
    method_for_hash_in(hash, &available_methods())
}

/// Write `method_id` to the session-wide global method compartment.
pub fn write_method(thread_mgr: &ITfThreadMgr, client_id: u32, method_id: &str) -> Result<()> {
    let value = VARIANT::from(method_hash(method_id));
    // SAFETY: plain COM calls; `client_id` is the id TSF handed us at Activate.
    unsafe { method_compartment(thread_mgr)?.SetValue(client_id, &value) }
}

/// Resolve the method to activate when `TextService::Activate` runs:
/// 1. If the session-wide global compartment is already seeded, use it.
/// 2. Otherwise read `Settings::load().input_method`, validate against
///    `available_methods()` (falling back to `"telex"`), and seed the global
///    compartment so all subsequent/sandboxed apps converge on the same method.
pub fn resolve_initial_method(thread_mgr: &ITfThreadMgr, client_id: u32) -> String {
    if let Some(method) = read_method(thread_mgr) {
        return method;
    }
    let methods = available_methods();
    let saved = buttre_core::state::Settings::load().input_method;
    let chosen = if methods.iter().any(|(id, _)| id == &saved) {
        saved
    } else {
        "telex".to_string()
    };
    let _ = write_method(thread_mgr, client_id, &chosen);
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn space_toggles_digits_and_fkeys_select_slots() {
        assert_eq!(
            switch_command(0x20, true, true, false),
            Some(SwitchCommand::Toggle)
        );
        assert_eq!(
            switch_command(0x30, true, true, false),
            Some(SwitchCommand::TurnOff)
        );
        assert_eq!(
            switch_command(0x31, true, true, false),
            Some(SwitchCommand::SelectSlot(1))
        );
        assert_eq!(
            switch_command(0x39, true, true, false),
            Some(SwitchCommand::SelectSlot(9))
        );
        assert_eq!(
            switch_command(0x70, true, true, false),
            Some(SwitchCommand::SelectSlot(1))
        );
        assert_eq!(
            switch_command(0x71, true, true, false),
            Some(SwitchCommand::SelectSlot(2))
        );
        assert_eq!(
            switch_command(0x72, true, true, false),
            Some(SwitchCommand::SelectSlot(3))
        );
    }

    /// Windows intercepts Ctrl+Shift+0, so the key left of `1` must turn
    /// buttre off too.
    #[test]
    fn backtick_turns_off_like_zero() {
        assert_eq!(
            switch_command(0xC0, true, true, false),
            Some(SwitchCommand::TurnOff)
        );
        assert_eq!(switch_command(0xC0, false, false, false), None, "plain `");
    }

    /// Plain keys, Ctrl-only (including IDE Ctrl+Space), Shift-only, and Alt
    /// combos are left alone.
    #[test]
    fn other_chords_are_left_alone() {
        assert_eq!(switch_command(0x20, true, false, false), None, "Ctrl+Space");
        assert_eq!(switch_command(0x31, false, false, false), None);
        assert_eq!(switch_command(0x31, true, false, false), None);
        assert_eq!(switch_command(0x31, false, true, false), None);
        assert_eq!(switch_command(0x31, true, true, true), None);
        assert_eq!(
            switch_command(0x5A, true, true, false),
            None,
            "Ctrl+Shift+Z"
        );
    }

    #[test]
    fn bundled_methods_have_unique_nonzero_hashes_and_round_trip() {
        let keyboards = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../keyboards");
        let methods = available_methods_in(&[&keyboards]);
        assert!(methods.len() >= 4, "built-ins + bundled TOML keyboards");
        assert!(!methods.iter().any(|(id, _)| id == "english"));
        assert_eq!(methods[0].0, "telex");
        assert_eq!(methods[1].0, "vni");
        assert_eq!(methods[2].0, "nom");

        let mut seen = HashSet::new();
        for (id, _) in &methods {
            let h = method_hash(id);
            assert_ne!(h, 0, "hash for '{id}' must be non-zero");
            assert!(seen.insert(h), "hash collision on '{id}'");
            assert_eq!(
                method_for_hash_in(h, &methods).as_deref(),
                Some(id.as_str())
            );
        }
        assert_eq!(method_for_hash_in(0, &methods), None);
    }

    #[test]
    fn slots_follow_method_order() {
        let methods = available_methods_in(&[Path::new("does-not-exist")]);
        assert_eq!(
            method_for_slot_in(&methods, 1).map(|(id, _)| id.as_str()),
            Some("telex")
        );
        assert_eq!(
            method_for_slot_in(&methods, 2).map(|(id, _)| id.as_str()),
            Some("vni")
        );
        assert_eq!(
            method_for_slot_in(&methods, 3).map(|(id, _)| id.as_str()),
            Some("nom")
        );
        assert!(method_for_slot_in(&methods, 0).is_none());
        assert!(method_for_slot_in(&methods, 4).is_none());
    }
}
