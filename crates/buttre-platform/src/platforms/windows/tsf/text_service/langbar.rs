// SPDX-License-Identifier: GPL-3.0-only
//! buttre's input-mode button next to the taskbar's "ENG" indicator (`ADR-0006`).
//!
//! Windows 11 shows only the language abbreviation for every keyboard of a
//! language; an IME's own state appears through a language-bar item with
//! `GUID_LBI_INPUTMODE` — the same slot Microsoft's Chinese and Japanese IMEs
//! use. Ours appears whenever `buttre Vietnamese` is selected and automatically
//! disappears when switching to another Windows keyboard (such as US):
//! - Left click: toggle typing on/off (`Ctrl+Shift+Space`).
//! - Right click: full Hook-equivalent menu (`Bật bộ gõ`, `Chữ Việt ▸ Telex/VNI`,
//!   `Chữ Nôm`, all custom TOML keyboards, quick switch to Hook mode, and
//!   `Cấu hình…`).

use std::cell::RefCell;

use windows::core::{implement, Error, Interface, Ref, Result, BSTR, GUID};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, POINT, RECT};
use windows::Win32::System::Ole::{CONNECT_E_ADVISELIMIT, CONNECT_E_CANNOTCONNECT};
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::HICON;

use super::mode_icon;
use super::mode_menu::{self, MenuChoice};
use super::switching;
use crate::platforms::windows::tsf::settings_launcher;
use crate::platforms::windows::tsf::CLSID_BUTTRE_TEXT_SERVICE;

/// The only sink cookie: TSF advises one `ITfLangBarItemSink` per item.
const SINK_COOKIE: u32 = 1;

/// Action triggered by the taskbar mode button and handled by `TextService`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeAction {
    Toggle,
    SelectMethod(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ButtonState {
    method_id: String,
    method_name: String,
    on: bool,
}

/// The language-bar button. `on_action` runs on left click or method/toggle
/// selection from the right-click menu.
#[implement(ITfLangBarItem, ITfLangBarItemButton, ITfSource)]
pub struct ModeButton {
    state: RefCell<ButtonState>,
    sink: RefCell<Option<ITfLangBarItemSink>>,
    on_action: Box<dyn Fn(ModeAction)>,
}

impl ModeButton {
    pub fn new(method_id: &str, on: bool, on_action: Box<dyn Fn(ModeAction)>) -> Self {
        Self {
            state: RefCell::new(ButtonState {
                method_id: method_id.to_string(),
                method_name: switching::display_name_for(method_id),
                on,
            }),
            sink: RefCell::new(None),
            on_action,
        }
    }

    /// Show `method_id` / `on`; asks Windows to redraw only when it changed.
    pub fn set_state(&self, method_id: &str, on: bool) {
        let unchanged = {
            let current = self.state.borrow();
            current.method_id == method_id && current.on == on
        };
        if unchanged {
            return;
        }
        let next = ButtonState {
            method_id: method_id.to_string(),
            method_name: switching::display_name_for(method_id),
            on,
        };
        *self.state.borrow_mut() = next;
        // Clone out before the call: OnUpdate re-enters GetIcon/GetText.
        let sink = self.sink.borrow().clone();
        if let Some(sink) = sink {
            // SAFETY: plain COM call on the sink TSF advised.
            let _ = unsafe { sink.OnUpdate(TF_LBI_ICON | TF_LBI_TEXT | TF_LBI_TOOLTIP) };
        }
    }

    /// "buttre: Telex" / "buttre: tắt (Ctrl+Shift+Space để bật)" — tooltip and
    /// accessible text.
    fn label(&self) -> String {
        let state = self.state.borrow();
        if !state.on {
            return "buttre: tắt (Ctrl+Shift+Space để bật)".to_string();
        }
        format!("buttre: {}", state.method_name)
    }
}

impl ITfLangBarItem_Impl for ModeButton_Impl {
    // Signature fixed by the windows-rs-generated trait (COM vtable
    // contract) — cannot be `unsafe fn`; the write is scoped below.
    #[allow(clippy::not_unsafe_ptr_arg_deref)]
    fn GetInfo(&self, pinfo: *mut TF_LANGBARITEMINFO) -> Result<()> {
        if pinfo.is_null() {
            return Err(E_INVALIDARG.into());
        }
        let mut description = [0u16; 32];
        for (slot, unit) in description.iter_mut().zip("buttre".encode_utf16()) {
            *slot = unit;
        }
        // SAFETY: TSF passes a writable TF_LANGBARITEMINFO; null checked above.
        unsafe {
            *pinfo = TF_LANGBARITEMINFO {
                clsidService: CLSID_BUTTRE_TEXT_SERVICE,
                guidItem: GUID_LBI_INPUTMODE,
                dwStyle: TF_LBI_STYLE_BTN_BUTTON | TF_LBI_STYLE_SHOWNINTRAY,
                ulSort: 0,
                szDescription: description,
            };
        }
        Ok(())
    }

    fn GetStatus(&self) -> Result<u32> {
        Ok(0)
    }

    fn Show(&self, _fshow: windows::core::BOOL) -> Result<()> {
        Ok(())
    }

    fn GetTooltipString(&self) -> Result<BSTR> {
        Ok(BSTR::from(self.label()))
    }
}

impl ITfLangBarItemButton_Impl for ModeButton_Impl {
    fn OnClick(&self, click: TfLBIClick, pt: &POINT, _prcarea: *const RECT) -> Result<()> {
        if click == TF_LBI_CLK_LEFT {
            (self.on_action)(ModeAction::Toggle);
        } else if click == TF_LBI_CLK_RIGHT {
            // Snapshot and drop the RefCell borrow BEFORE TrackPopupMenuEx:
            // modal message pumping can re-enter GetIcon/set_state.
            let (method_id, on) = {
                let state = self.state.borrow();
                (state.method_id.clone(), state.on)
            };
            let methods = switching::available_methods();
            match mode_menu::show(*pt, &method_id, on, &methods) {
                Some(MenuChoice::Toggle) => (self.on_action)(ModeAction::Toggle),
                Some(MenuChoice::SelectMethod(id)) => {
                    (self.on_action)(ModeAction::SelectMethod(id));
                }
                Some(MenuChoice::SwitchToHook) => settings_launcher::open_hook(&method_id),
                Some(MenuChoice::Settings) => settings_launcher::open_settings(),
                None => {}
            }
        }
        Ok(())
    }

    fn InitMenu(&self, _pmenu: Ref<'_, ITfMenu>) -> Result<()> {
        Ok(())
    }

    fn OnMenuSelect(&self, _wid: u32) -> Result<()> {
        Ok(())
    }

    fn GetIcon(&self) -> Result<HICON> {
        let state = self.state.borrow().clone();
        mode_icon::icon_for(&state.method_id, state.on).ok_or_else(|| Error::from(E_FAIL))
    }

    fn GetText(&self) -> Result<BSTR> {
        Ok(BSTR::from(self.label()))
    }
}

impl ITfSource_Impl for ModeButton_Impl {
    // Signature fixed by the windows-rs-generated trait (COM vtable
    // contract) — cannot be `unsafe fn`; the read is scoped below.
    #[allow(clippy::not_unsafe_ptr_arg_deref)]
    fn AdviseSink(&self, riid: *const GUID, punk: Ref<'_, windows::core::IUnknown>) -> Result<u32> {
        // SAFETY: TSF passes a valid IID pointer for the duration of the call.
        if riid.is_null() || unsafe { *riid } != ITfLangBarItemSink::IID {
            return Err(CONNECT_E_CANNOTCONNECT.into());
        }
        if self.sink.borrow().is_some() {
            return Err(CONNECT_E_ADVISELIMIT.into());
        }
        let sink: ITfLangBarItemSink = punk.ok()?.cast()?;
        *self.sink.borrow_mut() = Some(sink);
        Ok(SINK_COOKIE)
    }

    fn UnadviseSink(&self, dwcookie: u32) -> Result<()> {
        if dwcookie != SINK_COOKIE || self.sink.borrow_mut().take().is_none() {
            return Err(CONNECT_E_CANNOTCONNECT.into());
        }
        Ok(())
    }
}
