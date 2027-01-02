// SPDX-License-Identifier: GPL-3.0-only
//! Query and switch the Windows session's active keyboard profile (`ADR-0006`).
//!
//! Used by `method_owner`, `main.rs` (`--hook` switch-away), and `tray_app.rs`
//! (detecting when the user switches `Win+Space` back to `buttre Vietnamese` so
//! the Hook tray can exit cleanly).

use windows::core::{w, GUID};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, GetKeyboardLayoutList, LoadKeyboardLayoutW, ACTIVATE_KEYBOARD_LAYOUT_FLAGS,
    HKL, KLF_ACTIVATE, KLF_SUBSTITUTE_OK,
};
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfileMgr, GUID_TFCAT_TIP_KEYBOARD,
    TF_INPUTPROCESSORPROFILE, TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE, TF_IPPMF_FORSESSION,
    TF_IPP_FLAG_ENABLED, TF_PROFILETYPE_INPUTPROCESSOR, TF_PROFILETYPE_KEYBOARDLAYOUT,
};

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST,
};

use super::CLSID_BUTTRE_TEXT_SERVICE;

/// RAII STA COM guard. Win32 COM refcounts every successful `CoInitializeEx`
/// (`S_OK` AND `S_FALSE`), so balancing `co_hr.is_ok()` leaves an already-STA
/// thread (like winit's UI thread) at its original refcount while cleanly
/// tearing down COM on fresh threads (`main.rs`, tests).
struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn init() -> Self {
        // SAFETY: `CoInitializeEx` has no preconditions on any thread; we only
        // uninitialize on Drop when `hr.is_ok()`, matching Win32's refcount rule.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self {
            should_uninit: hr.is_ok(),
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: balances the successful `CoInitializeEx` in `Self::init`.
            // Callers drop all COM interface pointers in an inner scope before
            // this guard drops.
            unsafe {
                CoUninitialize();
            }
        }
    }
}

/// True when `buttre Vietnamese` is currently the active Windows keyboard
/// profile for this session/thread. Degrades safely to `false` on any COM error.
pub fn is_buttre_profile_active() -> bool {
    let _com = ComGuard::init();
    // SAFETY: COM is initialized by `_com` (or already initialized in another
    // apartment); `CLSID_TF_InputProcessorProfiles` is a system CLSID and
    // `profile` is a stack POD struct. All COM objects drop before `_com`.
    unsafe {
        let Ok(manager) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) else {
            return false;
        };
        let mut profile = TF_INPUTPROCESSORPROFILE::default();
        if manager
            .GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut profile)
            .is_err()
        {
            return false;
        }
        profile.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR
            && profile.clsid == CLSID_BUTTRE_TEXT_SERVICE
    }
}

/// The menu proves TSF was active in the host. Never short-circuit based on
/// the new process's thread profile, which may already be US.
/// Returns false unless both session activation and foreground handover succeed.
pub fn switch_from_tsf_menu() -> bool {
    let _com = ComGuard::init();
    // SAFETY: COM interfaces stay on this thread and drop before `_com`.
    // HWNDs are queried, not dereferenced; the posted HKL is a system handle.
    unsafe {
        let Ok(manager) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) else {
            return false;
        };
        let Some(us) = loaded_hkls_preferring_us()
            .into_iter()
            .find(|hkl| hkl_priority(hkl.0 as usize) == 0)
            .or_else(|| {
                LoadKeyboardLayoutW(w!("00000409"), ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0)).ok()
            })
        else {
            return false;
        };
        if let Err(e) = manager.ActivateProfile(
            TF_PROFILETYPE_KEYBOARDLAYOUT,
            0x0409,
            &GUID::zeroed(),
            &GUID::zeroed(),
            us,
            TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
        ) {
            tracing::warn!("US session activation failed: {e}");
            return false;
        }
        // Windows delivers the request asynchronously, and foreground focus
        // may still be settling right after `mode_menu::show` destroys its
        // temporary owner HWND. Bound the startup wait.
        let mut last_posted_hwnd = None;
        for _ in 0..40 {
            let hwnd = GetForegroundWindow();
            let tid = GetWindowThreadProcessId(hwnd, None);
            if tid != 0 && last_posted_hwnd != Some(hwnd) {
                last_posted_hwnd = Some(hwnd);
                if let Err(e) = PostMessageW(
                    Some(hwnd),
                    WM_INPUTLANGCHANGEREQUEST,
                    WPARAM(0),
                    LPARAM(us.0 as isize),
                ) {
                    tracing::warn!("Foreground keyboard request failed: {e}");
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
            let hwnd = GetForegroundWindow();
            let tid = GetWindowThreadProcessId(hwnd, None);
            if tid == 0 {
                continue;
            }
            let mut profile = TF_INPUTPROCESSORPROFILE::default();
            if manager
                .GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut profile)
                .is_ok()
                && us_handover_complete(&profile, GetKeyboardLayout(tid))
            {
                crate::platforms::windows::transport_claim::clear_claim();
                return true;
            }
        }
    }
    false
}

fn us_handover_complete(profile: &TF_INPUTPROCESSORPROFILE, foreground: HKL) -> bool {
    profile.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT
        && hkl_priority(profile.hkl.0 as usize) == 0
        && profile.hkl == foreground
}

/// Switch the Windows session away from `buttre Vietnamese` to a non-buttre
/// keyboard layout (preferring `English (US)` `0x04090409`) so the TSF text
/// service deactivates and its taskbar mode icon disappears before Hook starts.
///
/// Returns `true` when `buttre` is no longer the active profile afterwards.
pub fn switch_to_non_buttre_keyboard() -> bool {
    if !is_buttre_profile_active() {
        crate::platforms::windows::transport_claim::clear_claim();
        return true;
    }

    let switched = {
        let _com = ComGuard::init();
        switch_under_com()
    };

    if switched || !is_buttre_profile_active() {
        crate::platforms::windows::transport_claim::clear_claim();
        return true;
    }
    false
}

/// Inner switch helper; caller holds `ComGuard` and checks `is_buttre_profile_active`.
fn switch_under_com() -> bool {
    // SAFETY: COM is initialized by the caller's `ComGuard`; every COM object
    // created here drops before returning to the caller.
    unsafe {
        let Ok(manager) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) else {
            return false;
        };

        let flags = TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE;

        // Pass 1: loaded session keyboard layouts (`HKL`), trying US English first.
        for hkl in loaded_hkls_preferring_us() {
            let langid = (hkl.0 as usize & 0xFFFF) as u16;
            if manager
                .ActivateProfile(
                    TF_PROFILETYPE_KEYBOARDLAYOUT,
                    langid,
                    &GUID::zeroed(),
                    &GUID::zeroed(),
                    hkl,
                    flags,
                )
                .is_ok()
                && !is_active_on(&manager)
            {
                return true;
            }
        }

        // Pass 2: enumerate all enabled non-buttre profiles, layouts before TIPs.
        if let Ok(enumerator) = manager.EnumProfiles(0) {
            let mut layouts = Vec::new();
            let mut tips = Vec::new();
            let mut batch = [TF_INPUTPROCESSORPROFILE::default(); 16];
            loop {
                let mut fetched = 0u32;
                let hr = enumerator.Next(&mut batch, &mut fetched);
                if fetched == 0 {
                    break;
                }
                for p in &batch[..fetched as usize] {
                    if p.clsid == CLSID_BUTTRE_TEXT_SERVICE {
                        continue;
                    }
                    if (p.dwFlags & TF_IPP_FLAG_ENABLED) == 0 {
                        continue;
                    }
                    if p.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT {
                        layouts.push(*p);
                    } else if p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR {
                        tips.push(*p);
                    }
                }
                if hr.is_err() || (fetched as usize) < batch.len() {
                    break;
                }
            }
            for p in layouts.into_iter().chain(tips) {
                if manager
                    .ActivateProfile(
                        p.dwProfileType,
                        p.langid,
                        &p.clsid,
                        &p.guidProfile,
                        p.hkl,
                        flags,
                    )
                    .is_ok()
                    && !is_active_on(&manager)
                {
                    return true;
                }
            }
        }

        // Pass 3: last resort — load the US layout handle if the user removed
        // every other keyboard from Windows.
        let load_flags = ACTIVATE_KEYBOARD_LAYOUT_FLAGS(KLF_ACTIVATE.0 | KLF_SUBSTITUTE_OK.0);
        if let Ok(us_hkl) = LoadKeyboardLayoutW(w!("00000409"), load_flags) {
            let _ = manager.ActivateProfile(
                TF_PROFILETYPE_KEYBOARDLAYOUT,
                0x0409,
                &GUID::zeroed(),
                &GUID::zeroed(),
                us_hkl,
                flags,
            );
            if !is_active_on(&manager) {
                return true;
            }
        }

        !is_active_on(&manager)
    }
}

/// Check active profile using an already-created `ITfInputProcessorProfileMgr`.
fn is_active_on(manager: &ITfInputProcessorProfileMgr) -> bool {
    let mut profile = TF_INPUTPROCESSORPROFILE::default();
    // SAFETY: `manager` is a live COM interface on this thread; `profile` is a
    // stack POD struct.
    unsafe {
        manager
            .GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut profile)
            .is_ok()
            && profile.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR
            && profile.clsid == CLSID_BUTTRE_TEXT_SERVICE
    }
}

/// Loaded session `HKL`s ordered with `0x04090409` (US) first, then other
/// `0x0409` layouts, then everything else.
fn loaded_hkls_preferring_us() -> Vec<HKL> {
    // SAFETY: two-step `GetKeyboardLayoutList` query with `None` for count then
    // a caller-owned buffer sized to that count.
    let mut hkls = unsafe {
        let count = GetKeyboardLayoutList(None);
        if count <= 0 {
            return Vec::new();
        }
        let mut buf = vec![HKL::default(); count as usize];
        let filled = GetKeyboardLayoutList(Some(&mut buf));
        if filled <= 0 {
            return Vec::new();
        }
        buf.truncate(filled as usize);
        buf
    };
    hkls.sort_by_key(|hkl| hkl_priority(hkl.0 as usize));
    hkls
}

/// Pure priority key for preferring plain US English (`0x04090409`) first.
fn hkl_priority(raw: usize) -> u8 {
    let low32 = raw & 0xFFFF_FFFF;
    if low32 == 0x0409_0409 {
        0
    } else if (low32 & 0xFFFF) == 0x0409 {
        1
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn us_english_hkl_is_prioritized_first() {
        // Windows HKL layout: high word = device/layout id, low word = LANGID.
        // 0x0409_0409 = standard US, 0xF001_0409 = another en-US layout (Dvorak).
        let mut raw = [0x0411_0411usize, 0xF001_0409, 0x0409_0409, 0x042A_042A];
        raw.sort_by_key(|&v| hkl_priority(v));
        assert_eq!(raw[0], 0x0409_0409);
        assert_eq!(raw[1], 0xF001_0409);
    }

    #[test]
    fn menu_requires_us_in_both_process_and_foreground() {
        let us = HKL(0x0409_0409usize as _);
        let other = HKL(0x042A_042Ausize as _);
        let mut profile = TF_INPUTPROCESSORPROFILE {
            dwProfileType: TF_PROFILETYPE_KEYBOARDLAYOUT,
            hkl: us,
            ..Default::default()
        };
        assert!(!us_handover_complete(&profile, other));
        assert!(us_handover_complete(&profile, us));
        profile.hkl = other;
        assert!(!us_handover_complete(&profile, other));
        profile.hkl = us;
        profile.dwProfileType = TF_PROFILETYPE_INPUTPROCESSOR;
        assert!(!us_handover_complete(&profile, us));
    }

    #[test]
    fn probing_active_profile_never_panics() {
        let _ = is_buttre_profile_active();
    }
}
