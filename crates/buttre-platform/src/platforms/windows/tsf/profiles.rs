//! Single TSF language profile for Windows (`ADR-0006`).
//!
//! Windows registers ONE keyboard entry (`buttre Vietnamese`) instead of one
//! per input method: `Win+Space` stays a clean switch between US/other OS
//! layouts and `buttre`, while choosing Telex, VNI, Chữ Nôm, ethnic and custom
//! TOML keyboards happens inside buttre via the taskbar mode icon menu
//! (`langbar.rs` / `mode_menu.rs`) and `Ctrl+Shift+1…9` (`switching.rs`).
//!
//! GUIDs must never change once shipped: Windows records the user's added
//! keyboard by profile GUID, and a profile that disappears takes the user's
//! choice with it (and leaves a dead `Preload` entry behind).

use windows::core::GUID;

/// The single shipped Windows TSF profile GUID — identical to the original
/// single-profile (and later Telex) GUID so upgrading users keep their added
/// keyboard seamlessly as `buttre Vietnamese`.
pub const BUTTRE_PROFILE: GUID = GUID::from_u128(0xB7447743_7652_4AB6_8D82_250D935EBCC0);

/// Display name shown in Windows Settings and the `Win+Space` switcher.
pub const BUTTRE_DESCRIPTION: &str = "buttre Vietnamese";

/// One keyboard entry Windows offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileEntry {
    pub guid: GUID,
    /// Name shown in Settings and the `Win+Space` list.
    pub description: String,
}

/// The single Windows TSF profile entry.
pub fn single_profile() -> ProfileEntry {
    ProfileEntry {
        guid: BUTTRE_PROFILE,
        description: BUTTRE_DESCRIPTION.to_string(),
    }
}

/// Every TSF profile to register in Windows (always the single
/// `buttre Vietnamese` entry). Keeping a `Vec` lets `registration.rs` reuse
/// its `prune_stale_profiles` pass to remove legacy per-method `HKLM` keys on
/// upgrade.
pub fn profiles() -> Vec<ProfileEntry> {
    vec![single_profile()]
}

/// Registry/GUID text form `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`, upper
/// case like the rest of buttre's registry keys.
pub fn guid_string(guid: &GUID) -> String {
    format!("{{{guid:?}}}").to_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Users who added buttre before this change keep their keyboard without
    /// re-adding anything in Windows Settings.
    #[test]
    fn single_profile_keeps_the_original_shipped_guid() {
        assert_eq!(
            guid_string(&BUTTRE_PROFILE),
            "{B7447743-7652-4AB6-8D82-250D935EBCC0}"
        );
        let entries = profiles();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].guid, BUTTRE_PROFILE);
        assert_eq!(entries[0].description, BUTTRE_DESCRIPTION);
    }
}
