// SPDX-License-Identifier: GPL-3.0-only
//! Right-click menu of the input-mode button (`langbar.rs`): full Hook-tray
//! equivalent (`Bật bộ gõ`, `Chữ Việt ▸ Telex / VNI`, `Chữ Nôm`, all custom
//! keyboards, quick switch to Hook mode, and `Cấu hình…`) rendered via native
//! Win32 `CreatePopupMenu` with zero extra runtime dependencies (`ADR-0006`).

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{LPARAM, POINT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DestroyMenu, DestroyWindow, PostMessageW,
    SetForegroundWindow, TrackPopupMenuEx, MENU_ITEM_FLAGS, MF_CHECKED, MF_POPUP, MF_SEPARATOR,
    MF_STRING, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_NULL, WS_EX_TOOLWINDOW, WS_POPUP,
};

/// What the user picked from the TSF taskbar mode icon menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuChoice {
    Toggle,
    SelectMethod(String),
    SwitchToHook,
    Settings,
}

const ID_TOGGLE: u32 = 1;
const ID_TELEX: u32 = 2;
const ID_VNI: u32 = 3;
const ID_NOM: u32 = 4;
const ID_SWITCH_TO_HOOK: u32 = 5;
const ID_SETTINGS: u32 = 6;
const ID_CUSTOM_BASE: u32 = 100;

/// Map a Win32 menu command id back to [`MenuChoice`]. Pure helper for testing.
fn choice_from_id(id: u32, custom_ids: &[String]) -> Option<MenuChoice> {
    match id {
        0 => None,
        ID_TOGGLE => Some(MenuChoice::Toggle),
        ID_TELEX => Some(MenuChoice::SelectMethod("telex".to_string())),
        ID_VNI => Some(MenuChoice::SelectMethod("vni".to_string())),
        ID_NOM => Some(MenuChoice::SelectMethod("nom".to_string())),
        ID_SWITCH_TO_HOOK => Some(MenuChoice::SwitchToHook),
        ID_SETTINGS => Some(MenuChoice::Settings),
        other if other >= ID_CUSTOM_BASE => custom_ids
            .get((other - ID_CUSTOM_BASE) as usize)
            .cloned()
            .map(MenuChoice::SelectMethod),
        _ => None,
    }
}

/// Encode a Rust `&str` as a NUL-terminated UTF-16 buffer for Win32 APIs.
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `MF_STRING | MF_CHECKED` when `checked`, else `MF_STRING`.
fn item_flags(checked: bool) -> MENU_ITEM_FLAGS {
    if checked {
        MF_STRING | MF_CHECKED
    } else {
        MF_STRING
    }
}

/// Show the full buttre menu at screen point `at` and wait for the choice
/// (`None` when dismissed).
pub fn show(
    at: POINT,
    current_method: &str,
    on: bool,
    methods: &[(String, String)],
) -> Option<MenuChoice> {
    let custom_entries: Vec<(String, String)> = methods
        .iter()
        .filter(|(id, _)| !matches!(id.as_str(), "english" | "telex" | "vni" | "nom"))
        .cloned()
        .collect();
    let custom_ids: Vec<String> = custom_entries.iter().map(|(id, _)| id.clone()).collect();

    // SAFETY: every Win32 handle created here is destroyed before returning.
    // Every `PCWSTR` points into either a static wide literal or a `Vec<u16>`
    // kept alive across the `AppendMenuW` call (Win32 copies menu strings).
    // Once `chu_viet` is attached to `menu` via `MF_POPUP`, `DestroyMenu(menu)`
    // destroys it recursively; it is only destroyed separately if attaching
    // fails. The throwaway owner window belongs to THIS thread because the
    // taskbar under `at` belongs to Explorer.
    unsafe {
        let owner = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("STATIC"),
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
        .ok()?;
        let menu = match CreatePopupMenu() {
            Ok(menu) => menu,
            Err(_) => {
                let _ = DestroyWindow(owner);
                return None;
            }
        };

        // 0. Bật bộ gõ
        let _ = AppendMenuW(
            menu,
            item_flags(on),
            ID_TOGGLE as usize,
            w!("Bật bộ gõ\tCtrl+Shift+Space"),
        );

        // 1. Chữ Việt submenu (Telex / VNI)
        if let Ok(chu_viet) = CreatePopupMenu() {
            let _ = AppendMenuW(
                chu_viet,
                item_flags(on && current_method == "telex"),
                ID_TELEX as usize,
                w!("Telex\tCtrl+Shift+1"),
            );
            let _ = AppendMenuW(
                chu_viet,
                item_flags(on && current_method == "vni"),
                ID_VNI as usize,
                w!("VNI\tCtrl+Shift+2"),
            );
            let sub_flags = if on && matches!(current_method, "telex" | "vni") {
                MF_POPUP | MF_CHECKED
            } else {
                MF_POPUP
            };
            if AppendMenuW(menu, sub_flags, chu_viet.0 as usize, w!("Chữ Việt")).is_err() {
                let _ = DestroyMenu(chu_viet);
            }
        }

        // 2. Chữ Nôm
        let _ = AppendMenuW(
            menu,
            item_flags(on && current_method == "nom"),
            ID_NOM as usize,
            w!("Chữ Nôm\tCtrl+Shift+3"),
        );

        // 3. Custom / ethnic keyboards
        for (idx, (id, name)) in custom_entries.iter().enumerate() {
            let label = if idx < 6 {
                format!("{name}\tCtrl+Shift+{}", idx + 4)
            } else {
                name.clone()
            };
            let wide = to_wide(&label);
            let _ = AppendMenuW(
                menu,
                item_flags(on && current_method == id),
                (ID_CUSTOM_BASE + idx as u32) as usize,
                PCWSTR(wide.as_ptr()),
            );
        }

        // 4. Hook handover & settings
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            ID_SWITCH_TO_HOOK as usize,
            w!("Chuyển sang chế độ Hook (app cũ/game)"),
        );
        let _ = AppendMenuW(menu, MF_STRING, ID_SETTINGS as usize, w!("Cấu hình…"));

        // Foreground first, WM_NULL after: the documented recipe so the menu
        // closes when the user clicks elsewhere.
        let _ = SetForegroundWindow(owner);
        let picked = TrackPopupMenuEx(
            menu,
            (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0,
            at.x,
            at.y,
            owner,
            None,
        );
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        let _ = DestroyWindow(owner);
        choice_from_id(picked.0 as u32, &custom_ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_map_to_choices() {
        let customs = vec!["cham".to_string(), "thai".to_string()];
        assert_eq!(choice_from_id(0, &customs), None, "dismissed");
        assert_eq!(
            choice_from_id(ID_TOGGLE, &customs),
            Some(MenuChoice::Toggle)
        );
        assert_eq!(
            choice_from_id(ID_TELEX, &customs),
            Some(MenuChoice::SelectMethod("telex".to_string()))
        );
        assert_eq!(
            choice_from_id(ID_VNI, &customs),
            Some(MenuChoice::SelectMethod("vni".to_string()))
        );
        assert_eq!(
            choice_from_id(ID_NOM, &customs),
            Some(MenuChoice::SelectMethod("nom".to_string()))
        );
        assert_eq!(
            choice_from_id(ID_SWITCH_TO_HOOK, &customs),
            Some(MenuChoice::SwitchToHook)
        );
        assert_eq!(
            choice_from_id(ID_SETTINGS, &customs),
            Some(MenuChoice::Settings)
        );
        assert_eq!(
            choice_from_id(ID_CUSTOM_BASE, &customs),
            Some(MenuChoice::SelectMethod("cham".to_string()))
        );
        assert_eq!(
            choice_from_id(ID_CUSTOM_BASE + 1, &customs),
            Some(MenuChoice::SelectMethod("thai".to_string()))
        );
        assert_eq!(choice_from_id(ID_CUSTOM_BASE + 2, &customs), None);
    }
}
