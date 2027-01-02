//! Windows-only integration tests — the whole `platforms::windows` module
//! tree does not exist on other targets.
#![cfg(windows)]

use buttre_core::state::macros::{MacroEntry, MacroFile, MacroStore};
use buttre_core::Action;
use buttre_platform::platforms::windows::tsf::text_service::composition::{
    Composition, PendingComposition,
};
use buttre_platform::platforms::windows::tsf::text_service::display_attribute::{
    DisplayAttributeInfo, GUID_DISPLAY_ATTRIBUTE_CONVERTED, GUID_DISPLAY_ATTRIBUTE_INPUT,
};
use buttre_platform::platforms::windows::tsf::text_service::vietnamese_engine::{
    CandidateMotion, VietnameseEngine, VietnameseMode,
};
use buttre_platform::platforms::windows::tsf::{com, logging, CLSID_BUTTRE_TEXT_SERVICE};
use std::sync::{Arc, Mutex};
use windows::core::{GUID, HSTRING};
use windows::Win32::UI::TextServices::ITfDisplayAttributeInfo;

/// An in-memory store with no entries — for tests about something other than
/// shorthand, so they never read the developer's real `macros.toml`.
fn empty_macro_store() -> Arc<Mutex<MacroStore>> {
    Arc::new(Mutex::new(MacroStore::default()))
}

/// An in-memory store with `vn` -> "Việt Nam" — never touches
/// `%APPDATA%`/`macros.toml`, unlike `MacroStore::load`/`load_gated`.
fn vn_macro_store() -> Arc<Mutex<MacroStore>> {
    let mut macros = std::collections::HashMap::new();
    macros.insert(
        "vn".to_string(),
        MacroEntry {
            expand: "Việt Nam".to_string(),
            enabled: true,
        },
    );
    Arc::new(Mutex::new(MacroStore::from_file(MacroFile { macros })))
}

#[test]
fn test_engine_basic() {
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());

    // Test basic transformation
    let actions = engine.process_key('a');
    // First 'a' should update composition with 'a'
    assert!(actions.iter().all(|a| matches!(
        a,
        Action::UpdateComposition { .. } | Action::Commit(_) | Action::DoNothing
    )));
}

#[test]
fn test_mode_switch() {
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());

    // Test Telex: a + s -> á
    engine.process_key('a');
    let actions = engine.process_key('s');
    assert!(actions
        .iter()
        .any(|a| matches!(a, Action::UpdateComposition { .. })));
    assert_eq!(engine.buffer_content(), "á");

    // Switch to VNI
    engine.set_mode(VietnameseMode::VNI);
    assert_eq!(engine.buffer_content(), ""); // Should reset

    // Test VNI: a + 1 -> á
    engine.process_key('a');
    let actions = engine.process_key('1');
    assert!(actions
        .iter()
        .any(|a| matches!(a, Action::UpdateComposition { .. })));
    assert_eq!(engine.buffer_content(), "á");
}

/// Regression for issue #4: `Keyboard::process` can return
/// `[ConfirmComposition(word), Commit(separator)]` for a single keystroke
/// (a punctuation/space key that both closes the current word run AND is
/// itself the character typed). `process_key` must surface both actions —
/// dropping the second is exactly how "xin." lost its trailing dot.
#[test]
fn test_process_key_surfaces_confirm_and_trailing_separator() {
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());
    engine.process_key('x');
    engine.process_key('i');
    engine.process_key('n');
    let actions = engine.process_key('.');

    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ConfirmComposition(_))),
        "expected a ConfirmComposition action, got {actions:?}"
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::Commit(text) if text == ".")),
        "the trailing separator must not be dropped, got {actions:?}"
    );
}

/// Phase 3 (wire-shorthand-tsf-linux) success criterion: a TSF engine with a
/// `vn` -> "Việt Nam" store wired in expands on the separator that closes the
/// word, and the separator itself is not swallowed (mirrors
/// `test_process_key_surfaces_confirm_and_trailing_separator` above).
#[test]
fn test_tsf_macro_expands_on_separator() {
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());
    engine.process_key('v');
    engine.process_key('n');
    let actions = engine.process_key(' ');

    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ConfirmComposition(text) if text == "Việt Nam")),
        "expected ConfirmComposition(\"Việt Nam\"), got {actions:?}"
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::Commit(text) if text == " ")),
        "the separator that closed the word must still be committed, got {actions:?}"
    );
}

/// Success criterion: `"vn"` + Enter/boundary commit also expands. TSF's own
/// Enter/reset-key handling in `text_service_stub.rs` queries
/// `boundary_repair()` BEFORE ending the composition, bypassing
/// `process_key`/`ConfirmComposition` entirely — this must independently
/// apply the same macro lookup (see `Keyboard::boundary_repair`).
#[test]
fn test_tsf_macro_expands_on_boundary_repair() {
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());
    engine.process_key('v');
    engine.process_key('n');

    assert_eq!(
        engine.boundary_repair(),
        Some("Việt Nam".to_string()),
        "Enter-path boundary_repair must expand the still-open \"vn\" run"
    );
}

/// Method switch (Telex<->VNI) must keep expansion working: `set_mode`
/// rebuilds the `Keyboard` but must re-inject the SAME shared macros store.
#[test]
fn test_tsf_macro_survives_mode_switch() {
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());
    engine.set_mode(VietnameseMode::VNI);

    engine.process_key('v');
    engine.process_key('n');
    let actions = engine.process_key(' ');

    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ConfirmComposition(text) if text == "Việt Nam")),
        "expansion must survive a Telex->VNI method switch, got {actions:?}"
    );
}

/// No store (shorthand off) must be byte-identical to today: composed
/// passthrough, never an expansion.
#[test]
fn test_tsf_no_macro_store_passes_through() {
    let store = Arc::new(Mutex::new(MacroStore::default()));
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, store);
    engine.process_key('v');
    engine.process_key('n');
    let actions = engine.process_key(' ');

    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::ConfirmComposition(text) if text == "Việt Nam")),
        "an empty/unwired store must never expand, got {actions:?}"
    );
}

#[test]
fn test_reset() {
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());
    engine.process_key('a');
    engine.reset();
    assert_eq!(engine.buffer_content(), "");
}

#[test]
fn test_pending_composition() {
    let pending = PendingComposition {
        text: HSTRING::from("test"),
        cursor: 2,
        previous_length: 0,
    };
    assert_eq!(pending.cursor, 2);
}

#[test]
fn test_create_attributes() {
    let input: ITfDisplayAttributeInfo = DisplayAttributeInfo::create_input().into();
    // Use GUID comparison
    assert_eq!(
        unsafe { input.GetGUID() }.unwrap(),
        GUID_DISPLAY_ATTRIBUTE_INPUT
    );

    let converted: ITfDisplayAttributeInfo = DisplayAttributeInfo::create_converted().into();
    assert_eq!(
        unsafe { converted.GetGUID() }.unwrap(),
        GUID_DISPLAY_ATTRIBUTE_CONVERTED
    );
}

#[test]
fn test_composition_state() {
    let comp = Composition::new();
    assert!(!comp.is_started());
    assert!(comp.get().is_none());

    comp.clear();
    assert!(!comp.is_started());
}

#[test]
fn test_pending_composition_defaults() {
    let pending = PendingComposition::default();
    assert!(pending.text.is_empty());
    assert_eq!(pending.cursor, 0);
}

// ── Nôm candidates ───────────────────────────────────────────────────────────
// Paging, wrapping and page-relative selection are covered where that logic
// lives, in `shared::candidates`. What matters HERE is the seam
// `text_service_stub::handle_candidate_key` leans on: with no list showing,
// every candidate operation must decline, because the key sink reads that
// refusal as "let the application have this key". A method that quietly
// succeeded on an empty list would swallow Escape, Space and the digits
// whenever Nôm was merely selected.

#[test]
fn candidate_ops_decline_when_no_list_is_showing() {
    // Telex offers no candidates ever — the same state Nôm is in before a
    // lookup hits.
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, empty_macro_store());
    assert!(engine.candidates().is_empty());

    assert!(
        !engine.dismiss_candidates(),
        "Escape must reach the application when no popup is up"
    );
    assert!(
        !engine.move_candidate_cursor(CandidateMotion::Next, 9),
        "arrow keys must keep their normal meaning"
    );
    assert_eq!(
        engine.select_candidate_at_page(0, 9),
        None,
        "digit 1 must type a 1"
    );
    assert_eq!(engine.select_current_candidate(), None);
}

#[test]
fn typing_a_word_leaves_no_candidates_in_telex() {
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, empty_macro_store());
    for ch in "tieengs".chars() {
        engine.process_key(ch);
    }
    assert_eq!(engine.buffer_content(), "tiếng");
    assert!(
        engine.candidates().is_empty(),
        "only Nôm produces candidates; a stray list here would hijack digits"
    );
}

#[test]
fn reset_drops_the_candidate_list() {
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Nom, empty_macro_store());
    engine.process_key('t');
    engine.reset();
    assert!(engine.candidates().is_empty());
}

#[test]
fn test_clsid() {
    // Just verify CLSID is valid
    assert_ne!(CLSID_BUTTRE_TEXT_SERVICE, GUID::zeroed());
}

#[test]
fn test_ref_counting() {
    // Note: This modifies global state, but should be safe in test environment
    let initial = com::dll_get_ref_count();
    com::dll_add_ref();
    assert_eq!(com::dll_get_ref_count(), initial + 1);
    com::dll_release();
    assert_eq!(com::dll_get_ref_count(), initial);
}

#[test]
fn test_init_logging() {
    logging::init_logging();
}

#[test]
fn test_log_debug() {
    logging::log_debug("test message");
}

// ── Word toggle (Ctrl+Shift+Z) ───────────────────────────────────────────────
// The chord itself is intercepted in `text_service_stub::OnKeyDown`, which
// needs a live TSF context; these cover the engine seam that branch calls.

/// Latest composition text the TSF stub would write for these actions.
fn composition_text(actions: &[Action]) -> Option<String> {
    actions.iter().rev().find_map(|a| match a {
        Action::UpdateComposition { text, .. } => Some(text.clone()),
        _ => None,
    })
}

#[test]
fn test_toggle_composition_flips_and_returns_an_update() {
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());
    for ch in "dads".chars() {
        engine.process_key(ch);
    }
    assert_eq!(engine.buffer_content(), "đá");

    let action = engine
        .toggle_composition()
        .expect("an open composition must be toggleable");
    match action {
        Action::UpdateComposition { text, cursor } => {
            assert_eq!(text, "dads");
            assert_eq!(cursor, text.chars().count());
        }
        other => panic!("expected UpdateComposition, got {other:?}"),
    }

    engine
        .toggle_composition()
        .expect("toggle must be bidirectional");
    assert_eq!(engine.buffer_content(), "đá");
}

#[test]
fn test_toggle_composition_literal_reaches_the_commit() {
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());
    for ch in "dads".chars() {
        engine.process_key(ch);
    }
    engine.toggle_composition().expect("toggle acts");

    let actions = engine.process_key(' ');
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ConfirmComposition(t) if t == "dads")),
        "the literal choice must be what the text service confirms: {actions:?}"
    );
}

#[test]
fn test_toggle_composition_freezes_continued_typing() {
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());
    for ch in "dad".chars() {
        engine.process_key(ch);
    }
    engine.toggle_composition().expect("toggle acts");
    let actions = engine.process_key('s');
    assert_eq!(composition_text(&actions).as_deref(), Some("dads"));
}

#[test]
fn test_toggle_composition_noop_when_nothing_is_composing() {
    // The stub relies on `None` here to fall through, leaving the host app's
    // own Ctrl+Shift+Z ("redo") working when we have no word to act on.
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());
    assert!(engine.toggle_composition().is_none());
}

// ── Backspace: the composition is rewritten whole, never from the delta ──────

#[test]
fn test_backspace_leaves_the_full_text_in_the_buffer() {
    // What the text service must write after a backspace is the WHOLE new
    // composition, and `buffer_content` is where that lives.
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());
    for ch in "tie".chars() {
        engine.process_key(ch);
    }
    assert_eq!(engine.buffer_content(), "tie");

    let action = engine.process_backspace();
    assert!(matches!(action, Action::Replace { .. }));
    assert_eq!(
        engine.buffer_content(),
        "ti",
        "the buffer holds the full post-backspace text"
    );
}

#[test]
fn test_backspace_action_is_a_delta_not_the_composition() {
    // Pins the mistake that broke Notepad: `Replace` means "delete N, insert
    // this tail". Deleting one plain letter carries NO text at all, so writing
    // the action's payload as the composition emptied it — and an empty
    // composition makes the application terminate it, resetting the engine
    // mid-word.
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());
    for ch in "tie".chars() {
        engine.process_key(ch);
    }
    match engine.process_backspace() {
        Action::Replace { text, .. } => assert!(
            text.is_empty(),
            "delta text was '{text}' — if this ever becomes the full string, \
             the stub's use of buffer_content() should be revisited"
        ),
        other => panic!("expected Replace, got {other:?}"),
    }
}

#[test]
fn test_backspacing_the_only_char_empties_the_buffer() {
    // The stub ends the composition instead of writing "" for this case.
    let mut engine = VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store());
    engine.process_key('t');
    engine.process_backspace();
    assert!(engine.buffer_content().is_empty());
}

// ── Method selection reaches the text service ───────────────────────────────

use buttre_platform::platforms::windows::tsf::text_service::vietnamese_engine::VietnameseMode as Mode;

/// The active TSF profile's method id (`profiles.rs`) is parsed here. A
/// mismatch is invisible at runtime — the service just keeps typing the wrong
/// method, which is exactly what happened when nothing parsed it at all.
#[test]
fn test_settings_ids_map_to_modes() {
    assert_eq!(Mode::from_settings_id("telex"), Mode::Telex);
    assert_eq!(Mode::from_settings_id("vni"), Mode::VNI);
    assert_eq!(Mode::from_settings_id("nom"), Mode::Nom);
}

#[test]
fn test_unknown_method_id_becomes_a_custom_lookup() {
    assert_eq!(
        Mode::from_settings_id("taynguyen"),
        Mode::Custom("taynguyen".to_string())
    );
}

#[test]
fn test_switching_mode_rebuilds_the_keyboard() {
    // Telex 'as' -> "á"; VNI needs 'a1' for the same. Proves the switch
    // actually replaced the keyboard rather than relabelling it.
    let mut engine = VietnameseEngine::new_with_macros(Mode::Telex, vn_macro_store());
    engine.process_key('a');
    engine.process_key('s');
    assert_eq!(engine.buffer_content(), "á");

    engine.set_mode(Mode::VNI);
    engine.process_key('a');
    engine.process_key('1');
    assert_eq!(engine.buffer_content(), "á");
}

// ── Explorer inline-rename regressions (Win32 `"Edit"` + CUAS `TF_SS_TRANSITORY`) ──

mod explorer_edit_cuas_tests {
    use super::*;
    use buttre_platform::platforms::windows::tsf::text_service::text_service_stub::{
        enable_edit_hwnd_commit_on_kill_focus, is_transitory_context, TextService,
    };
    use std::cell::{Cell, RefCell};
    use windows::core::{
        implement, w, ComObject, ComObjectInner, IUnknown, Interface, Ref, Result as WinResult,
        BOOL, GUID, HRESULT, PCWSTR, PWSTR,
    };
    use windows::Win32::Foundation::{E_NOTIMPL, HWND, LPARAM, POINT, RECT, S_FALSE, S_OK, WPARAM};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IDataObject, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, FORMATETC,
    };
    use windows::Win32::UI::TextServices::{
        CLSID_TF_ThreadMgr, ITextStoreACP, ITextStoreACPSink, ITextStoreACP_Impl,
        ITfCompositionSink, ITfContext, ITfContextOwnerCompositionServices, ITfDocumentMgr,
        ITfKeyEventSink, ITfThreadMgr, ITfThreadMgrEventSink, TEXT_STORE_LOCK_FLAGS,
        TF_IAS_QUERYONLY, TS_AE_END, TS_ATTRVAL, TS_RT_PLAIN, TS_RUNINFO, TS_SELECTIONSTYLE,
        TS_SELECTION_ACP, TS_SS_TRANSITORY, TS_STATUS, TS_TEXTCHANGE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, SendMessageW, WINDOW_EX_STYLE, WS_CHILD, WS_POPUP,
    };

    const EM_GETIMESTATUS: u32 = 0x00D9;
    const EMSIS_COMPOSITIONSTRING: usize = 0x0001;
    const EIMES_COMPLETECOMPSTRKILLFOCUS: usize = 0x0004;
    const VK_TAB: usize = 0x09;
    const VK_RETURN: usize = 0x0D;

    struct ComStaGuard(bool);
    impl ComStaGuard {
        fn init() -> Self {
            // SAFETY: Initializes STA COM on the current test thread; balanced by `CoUninitialize` in `Drop`.
            let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            Self(hr == S_OK || hr == S_FALSE)
        }
    }
    impl Drop for ComStaGuard {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: Paired 1:1 with a successful `CoInitializeEx` on this thread.
                unsafe { CoUninitialize() };
            }
        }
    }

    struct WindowGuard(HWND);
    impl Drop for WindowGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was created on this thread and is destroyed once on drop.
                unsafe {
                    let _ = DestroyWindow(self.0);
                }
            }
        }
    }

    struct ThreadMgrGuard {
        tm: ITfThreadMgr,
        client_id: u32,
    }
    impl ThreadMgrGuard {
        fn activate() -> Self {
            // SAFETY: System CLSID `CLSID_TF_ThreadMgr` instantiated on an initialized STA thread.
            let tm: ITfThreadMgr =
                unsafe { CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER) }
                    .expect("create ITfThreadMgr");
            // SAFETY: `tm` is a live `ITfThreadMgr`; deactivated on `Drop`.
            let client_id = unsafe { tm.Activate() }.expect("activate ITfThreadMgr");
            Self { tm, client_id }
        }
    }
    impl Drop for ThreadMgrGuard {
        fn drop(&mut self) {
            // SAFETY: Balances `tm.Activate()` in `ThreadMgrGuard::activate`.
            unsafe {
                let _ = self.tm.Deactivate();
            }
        }
    }

    /// Hermetic `ITextStoreACP` host for TSF integration tests.
    ///
    /// Runs completely in-memory without needing desktop foreground focus (so
    /// it succeeds reliably on headless CI runners and background terminals),
    /// while driving real `msctf.dll` `ITfContext` / `ITfComposition` sessions
    /// and optionally exposing a real Win32 `"Edit"` `HWND` via `GetWnd`.
    #[implement(ITextStoreACP)]
    struct TestTextStore {
        text: RefCell<Vec<u16>>,
        sel_start: Cell<usize>,
        sel_end: Cell<usize>,
        sink: RefCell<Option<ITextStoreACPSink>>,
        transitory: bool,
        hwnd: HWND,
    }

    impl TestTextStore {
        fn new(transitory: bool, hwnd: HWND) -> ComObject<Self> {
            Self {
                text: RefCell::new(Vec::new()),
                sel_start: Cell::new(0),
                sel_end: Cell::new(0),
                sink: RefCell::new(None),
                transitory,
                hwnd,
            }
            .into_object()
        }

        fn text_string(&self) -> String {
            String::from_utf16_lossy(&self.text.borrow())
        }

        fn clear_text(&self) {
            self.text.borrow_mut().clear();
            self.sel_start.set(0);
            self.sel_end.set(0);
        }
    }

    #[allow(clippy::not_unsafe_ptr_arg_deref)]
    impl ITextStoreACP_Impl for TestTextStore_Impl {
        fn AdviseSink(
            &self,
            _riid: *const GUID,
            punk: Ref<'_, IUnknown>,
            _dwmask: u32,
        ) -> WinResult<()> {
            let sink: ITextStoreACPSink = punk.ok()?.cast()?;
            *self.this.sink.borrow_mut() = Some(sink);
            Ok(())
        }

        fn UnadviseSink(&self, _punk: Ref<'_, IUnknown>) -> WinResult<()> {
            *self.this.sink.borrow_mut() = None;
            Ok(())
        }

        fn RequestLock(&self, dwlockflags: u32) -> WinResult<HRESULT> {
            let sink = self.this.sink.borrow().clone();
            if let Some(sink) = sink {
                // SAFETY: `sink` is the live `ITextStoreACPSink` advised by TSF.
                unsafe { sink.OnLockGranted(TEXT_STORE_LOCK_FLAGS(dwlockflags)) }.map(|()| S_OK)
            } else {
                Ok(S_OK)
            }
        }

        fn GetStatus(&self) -> WinResult<TS_STATUS> {
            Ok(TS_STATUS {
                dwDynamicFlags: 0,
                dwStaticFlags: if self.this.transitory {
                    TS_SS_TRANSITORY
                } else {
                    0
                },
            })
        }

        fn QueryInsert(
            &self,
            acpteststart: i32,
            acptestend: i32,
            _cch: u32,
            pacpresultstart: *mut i32,
            pacpresultend: *mut i32,
        ) -> WinResult<()> {
            // SAFETY: Both out-pointers are checked for null before writing.
            unsafe {
                if !pacpresultstart.is_null() {
                    *pacpresultstart = acpteststart;
                }
                if !pacpresultend.is_null() {
                    *pacpresultend = acptestend;
                }
            }
            Ok(())
        }

        fn GetSelection(
            &self,
            _ulindex: u32,
            ulcount: u32,
            pselection: *mut TS_SELECTION_ACP,
            pcfetched: *mut u32,
        ) -> WinResult<()> {
            // SAFETY: `pcfetched` and `pselection` are null-checked and `ulcount > 0` verified.
            unsafe {
                if !pcfetched.is_null() {
                    *pcfetched = 0;
                }
                if ulcount > 0 && !pselection.is_null() {
                    *pselection = TS_SELECTION_ACP {
                        acpStart: self.this.sel_start.get() as i32,
                        acpEnd: self.this.sel_end.get() as i32,
                        style: TS_SELECTIONSTYLE {
                            ase: TS_AE_END,
                            fInterimChar: BOOL(0),
                        },
                    };
                    if !pcfetched.is_null() {
                        *pcfetched = 1;
                    }
                }
            }
            Ok(())
        }

        fn SetSelection(&self, ulcount: u32, pselection: *const TS_SELECTION_ACP) -> WinResult<()> {
            if ulcount > 0 && !pselection.is_null() {
                let len = self.this.text.borrow().len();
                // SAFETY: `ulcount > 0` and `!pselection.is_null()` were checked above.
                let sel = unsafe { *pselection };
                let s = (sel.acpStart.max(0) as usize).min(len);
                let e = (sel.acpEnd.max(0) as usize).min(len);
                self.this.sel_start.set(s);
                self.this.sel_end.set(e);
            }
            Ok(())
        }

        fn GetText(
            &self,
            acpstart: i32,
            acpend: i32,
            pchplain: PWSTR,
            cchplainreq: u32,
            pcchplainret: *mut u32,
            prgruninfo: *mut TS_RUNINFO,
            cruninforeq: u32,
            pcruninforet: *mut u32,
            pacpnext: *mut i32,
        ) -> WinResult<()> {
            let buf = self.this.text.borrow();
            let start = (acpstart.max(0) as usize).min(buf.len());
            let end = if acpend < 0 {
                buf.len()
            } else {
                (acpend as usize).min(buf.len())
            };
            let slice = &buf[start..end.max(start)];
            let copy_len = if !pchplain.is_null() && cchplainreq > 0 {
                slice.len().min(cchplainreq as usize)
            } else {
                slice.len()
            };
            // SAFETY: All caller-supplied buffers and out-pointers are checked
            // for null and bounded by `cchplainreq` / `cruninforeq`.
            unsafe {
                if !pchplain.is_null() && cchplainreq > 0 && copy_len > 0 {
                    std::ptr::copy_nonoverlapping(slice.as_ptr(), pchplain.0, copy_len);
                }
                if !pcchplainret.is_null() {
                    *pcchplainret = if !pchplain.is_null() && cchplainreq > 0 {
                        copy_len as u32
                    } else {
                        0
                    };
                }
                if !prgruninfo.is_null() && cruninforeq > 0 {
                    *prgruninfo = TS_RUNINFO {
                        uCount: copy_len as u32,
                        r#type: TS_RT_PLAIN,
                    };
                    if !pcruninforet.is_null() {
                        *pcruninforet = 1;
                    }
                } else if !pcruninforet.is_null() {
                    *pcruninforet = 0;
                }
                if !pacpnext.is_null() {
                    *pacpnext = (start + copy_len) as i32;
                }
            }
            Ok(())
        }

        fn SetText(
            &self,
            _dwflags: u32,
            acpstart: i32,
            acpend: i32,
            pchtext: &PCWSTR,
            cch: u32,
        ) -> WinResult<TS_TEXTCHANGE> {
            let mut buf = self.this.text.borrow_mut();
            let start = (acpstart.max(0) as usize).min(buf.len());
            let end = (acpend.max(0) as usize).min(buf.len()).max(start);
            let incoming = if cch > 0 && !pchtext.is_null() {
                // SAFETY: `pchtext` is non-null and TSF guarantees `cch` UTF-16 units.
                unsafe { std::slice::from_raw_parts(pchtext.0, cch as usize) }
            } else {
                &[]
            };
            buf.splice(start..end, incoming.iter().copied());
            let new_end = start + incoming.len();
            self.this.sel_start.set(new_end);
            self.this.sel_end.set(new_end);
            Ok(TS_TEXTCHANGE {
                acpStart: start as i32,
                acpOldEnd: end as i32,
                acpNewEnd: new_end as i32,
            })
        }

        fn GetFormattedText(&self, _acpstart: i32, _acpend: i32) -> WinResult<IDataObject> {
            Err(E_NOTIMPL.into())
        }

        fn GetEmbedded(
            &self,
            _acppos: i32,
            _rguidservice: *const GUID,
            _riid: *const GUID,
        ) -> WinResult<IUnknown> {
            Err(E_NOTIMPL.into())
        }

        fn QueryInsertEmbedded(
            &self,
            _pguidservice: *const GUID,
            _pformatetc: *const FORMATETC,
        ) -> WinResult<BOOL> {
            Ok(BOOL(0))
        }

        fn InsertEmbedded(
            &self,
            _dwflags: u32,
            _acpstart: i32,
            _acpend: i32,
            _pdataobject: Ref<'_, IDataObject>,
        ) -> WinResult<TS_TEXTCHANGE> {
            Err(E_NOTIMPL.into())
        }

        fn InsertTextAtSelection(
            &self,
            dwflags: u32,
            pchtext: &PCWSTR,
            cch: u32,
            pacpstart: *mut i32,
            pacpend: *mut i32,
            pchange: *mut TS_TEXTCHANGE,
        ) -> WinResult<()> {
            let s = self.this.sel_start.get();
            let e = self.this.sel_end.get();
            if (dwflags & TF_IAS_QUERYONLY.0) != 0 {
                // SAFETY: Out-pointers are checked for null before writing.
                unsafe {
                    if !pacpstart.is_null() {
                        *pacpstart = s as i32;
                    }
                    if !pacpend.is_null() {
                        *pacpend = e as i32;
                    }
                }
                return Ok(());
            }
            let change = self.SetText(0, s as i32, e as i32, pchtext, cch)?;
            // SAFETY: Out-pointers are checked for null before writing.
            unsafe {
                if !pacpstart.is_null() {
                    *pacpstart = change.acpStart;
                }
                if !pacpend.is_null() {
                    *pacpend = change.acpNewEnd;
                }
                if !pchange.is_null() {
                    *pchange = change;
                }
            }
            Ok(())
        }

        fn InsertEmbeddedAtSelection(
            &self,
            _dwflags: u32,
            _pdataobject: Ref<'_, IDataObject>,
            _pacpstart: *mut i32,
            _pacpend: *mut i32,
            _pchange: *mut TS_TEXTCHANGE,
        ) -> WinResult<()> {
            Err(E_NOTIMPL.into())
        }

        fn RequestSupportedAttrs(
            &self,
            _dwflags: u32,
            _cfilterattrs: u32,
            _pafilterattrs: *const GUID,
        ) -> WinResult<()> {
            Ok(())
        }

        fn RequestAttrsAtPosition(
            &self,
            _acppos: i32,
            _cfilterattrs: u32,
            _pafilterattrs: *const GUID,
            _dwflags: u32,
        ) -> WinResult<()> {
            Ok(())
        }

        fn RequestAttrsTransitioningAtPosition(
            &self,
            _acppos: i32,
            _cfilterattrs: u32,
            _pafilterattrs: *const GUID,
            _dwflags: u32,
        ) -> WinResult<()> {
            Ok(())
        }

        fn FindNextAttrTransition(
            &self,
            _acpstart: i32,
            _acphalt: i32,
            _cfilterattrs: u32,
            _pafilterattrs: *const GUID,
            _dwflags: u32,
            pacpnext: *mut i32,
            pffound: *mut BOOL,
            plfoundoffset: *mut i32,
        ) -> WinResult<()> {
            // SAFETY: Out-pointers are checked for null before writing.
            unsafe {
                if !pacpnext.is_null() {
                    *pacpnext = 0;
                }
                if !pffound.is_null() {
                    *pffound = BOOL(0);
                }
                if !plfoundoffset.is_null() {
                    *plfoundoffset = 0;
                }
            }
            Ok(())
        }

        fn RetrieveRequestedAttrs(
            &self,
            _ulcount: u32,
            _paattrvals: *mut TS_ATTRVAL,
            pcfetched: *mut u32,
        ) -> WinResult<()> {
            // SAFETY: `pcfetched` is checked for null before writing.
            unsafe {
                if !pcfetched.is_null() {
                    *pcfetched = 0;
                }
            }
            Ok(())
        }

        fn GetEndACP(&self) -> WinResult<i32> {
            Ok(self.this.text.borrow().len() as i32)
        }

        fn GetActiveView(&self) -> WinResult<u32> {
            Ok(0)
        }

        fn GetACPFromPoint(
            &self,
            _vcview: u32,
            _ptscreen: *const POINT,
            _dwflags: u32,
        ) -> WinResult<i32> {
            Ok(0)
        }

        fn GetTextExt(
            &self,
            _vcview: u32,
            _acpstart: i32,
            _acpend: i32,
            prc: *mut RECT,
            pfclipped: *mut BOOL,
        ) -> WinResult<()> {
            // SAFETY: `prc` and `pfclipped` are checked for null before writing.
            unsafe {
                if !prc.is_null() {
                    *prc = RECT::default();
                }
                if !pfclipped.is_null() {
                    *pfclipped = BOOL(0);
                }
            }
            Ok(())
        }

        fn GetScreenExt(&self, _vcview: u32) -> WinResult<RECT> {
            Ok(RECT::default())
        }

        fn GetWnd(&self, _vcview: u32) -> WinResult<HWND> {
            Ok(self.this.hwnd)
        }
    }

    fn create_store_context(
        tsf: &ThreadMgrGuard,
        transitory: bool,
        hwnd: HWND,
    ) -> (ITfDocumentMgr, ITfContext, ComObject<TestTextStore>) {
        // SAFETY: `tsf.tm` is an active STA `ITfThreadMgr` and `store_unk` is a valid COM object.
        unsafe {
            let store = TestTextStore::new(transitory, hwnd);
            let store_acp: ITextStoreACP = store.to_interface();
            let store_unk: IUnknown = store_acp.cast().expect("cast ITextStoreACP to IUnknown");
            let dm = tsf.tm.CreateDocumentMgr().expect("CreateDocumentMgr");
            let mut ctx_opt: Option<ITfContext> = None;
            let mut cookie = 0u32;
            dm.CreateContext(
                tsf.client_id,
                0,
                Some(&store_unk),
                &mut ctx_opt,
                &mut cookie,
            )
            .expect("CreateContext");
            let ctx = ctx_opt.expect("ITfContext");
            dm.Push(&ctx).expect("Push context");
            (dm, ctx, store)
        }
    }

    fn create_hidden_parent_with_children() -> (WindowGuard, HWND, HWND) {
        // SAFETY: Creates standard Win32 system control classes (`Static`, `Edit`, `Button`)
        // as hidden windows owned by `WindowGuard` on the current thread.
        unsafe {
            // Hidden (`!WS_VISIBLE`) so tests never flash UI or disturb the
            // developer's foreground window.
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Static"),
                w!(""),
                WS_POPUP,
                0,
                0,
                240,
                120,
                None,
                None,
                None,
                None,
            )
            .expect("create hidden parent window");
            let guard = WindowGuard(parent);
            let edit = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Edit"),
                w!(""),
                WS_CHILD,
                0,
                0,
                200,
                24,
                Some(parent),
                None,
                None,
                None,
            )
            .expect("create Edit");
            let button = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Button"),
                w!("OK"),
                WS_CHILD,
                0,
                60,
                80,
                24,
                Some(parent),
                None,
                None,
                None,
            )
            .expect("create Button");
            (guard, edit, button)
        }
    }

    fn read_edit_ime_status(hwnd: HWND) -> usize {
        // SAFETY: `hwnd` is a live same-thread `"Edit"` window created by the test.
        unsafe {
            SendMessageW(
                hwnd,
                EM_GETIMESTATUS,
                Some(WPARAM(EMSIS_COMPOSITIONSTRING)),
                Some(LPARAM(0)),
            )
            .0 as usize
        }
    }

    #[test]
    fn enable_edit_hwnd_commit_on_kill_focus_sets_flag_only_on_edit() {
        let (_parent, edit, button) = create_hidden_parent_with_children();
        assert_eq!(
            read_edit_ime_status(edit) & EIMES_COMPLETECOMPSTRKILLFOCUS,
            0,
            "Win32 Edit defaults EIMES_COMPLETECOMPSTRKILLFOCUS to off"
        );

        assert!(enable_edit_hwnd_commit_on_kill_focus(edit));
        assert_ne!(
            read_edit_ime_status(edit) & EIMES_COMPLETECOMPSTRKILLFOCUS,
            0,
            "Edit must have EIMES_COMPLETECOMPSTRKILLFOCUS enabled"
        );

        assert!(
            !enable_edit_hwnd_commit_on_kill_focus(button),
            "non-Edit controls must not match"
        );
        assert!(!enable_edit_hwnd_commit_on_kill_focus(HWND::default()));
    }

    #[test]
    fn write_text_auto_enables_edit_kill_focus_flag_and_repairs_on_host_termination() {
        let _com = ComStaGuard::init();
        let tsf = ThreadMgrGuard::activate();
        let (_parent, edit, _button) = create_hidden_parent_with_children();
        let parent = _parent.0;
        let (dm, ctx, store) = create_store_context(&tsf, true, parent);

        assert!(
            is_transitory_context(&ctx),
            "context backed by TS_SS_TRANSITORY store must report transitory"
        );
        assert_eq!(
            read_edit_ime_status(edit) & EIMES_COMPLETECOMPSTRKILLFOCUS,
            0,
            "precondition: Edit starts with EIMES_COMPLETECOMPSTRKILLFOCUS disabled"
        );

        let service: ComObject<TextService> = TextService::new_for_test(
            VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store()),
            tsf.client_id,
        )
        .into_object();
        let comp_sink: ITfCompositionSink = service.to_interface();
        let key_sink: ITfKeyEventSink = service.to_interface();

        // 1. Typing a word into an Edit view automatically enables
        //    `EIMES_COMPLETECOMPSTRKILLFOCUS` on the Edit HWND.
        for ch in "tieengs".chars() {
            service.feed_char_for_test(&ctx, &comp_sink, ch);
        }
        assert_eq!(store.text_string(), "tiếng");
        assert_ne!(
            read_edit_ime_status(edit) & EIMES_COMPLETECOMPSTRKILLFOCUS,
            0,
            "starting a composition on an Edit view must enable EIMES_COMPLETECOMPSTRKILLFOCUS"
        );

        // External termination (what `CPS_COMPLETE` / `WM_KILLFOCUS` triggers):
        // composed text survives and engine resets.
        let owner_services: ITfContextOwnerCompositionServices =
            ctx.cast().expect("ITfContextOwnerCompositionServices");
        // SAFETY: Live COM interfaces on the current STA test thread.
        unsafe {
            owner_services
                .TerminateComposition(None)
                .expect("TerminateComposition");
            assert_eq!(store.text_string(), "tiếng");
            assert_eq!(
                key_sink
                    .OnTestKeyDown(&ctx, WPARAM(VK_RETURN), LPARAM(0))
                    .expect("OnTestKeyDown after termination"),
                BOOL(0),
                "OnCompositionTerminated must clear composition state"
            );
        }

        // 2. Boundary repair during `OnCompositionTerminated` (shorthand `"vn"`
        //    -> `"Việt Nam"` when clicking outside before pressing Space/Enter).
        store.clear_text();
        for ch in "vn".chars() {
            service.feed_char_for_test(&ctx, &comp_sink, ch);
        }
        assert_eq!(store.text_string(), "vn");
        // SAFETY: `owner_services` is a live interface on `ctx`.
        unsafe {
            owner_services
                .TerminateComposition(None)
                .expect("TerminateComposition on shorthand");
        }
        assert_eq!(
            store.text_string(),
            "Việt Nam",
            "OnCompositionTerminated must apply boundary_repair while write cookie ec is live"
        );

        // SAFETY: Balances `dm.Push(&ctx)` in `create_store_context`.
        unsafe {
            let _ = dm.Pop(0);
        }
    }

    #[test]
    fn transitory_enter_and_tab_eat_while_composing_and_commit_synchronously() {
        let _com = ComStaGuard::init();
        let tsf = ThreadMgrGuard::activate();
        let (_parent, _edit, _button) = create_hidden_parent_with_children();
        let parent = _parent.0;
        let (dm, ctx, store) = create_store_context(&tsf, true, parent);

        let service: ComObject<TextService> = TextService::new_for_test(
            VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store()),
            tsf.client_id,
        )
        .into_object();
        let comp_sink: ITfCompositionSink = service.to_interface();
        let key_sink: ITfKeyEventSink = service.to_interface();

        // SAFETY: `key_sink` and `ctx` are live COM interfaces on this STA thread.
        unsafe {
            // Case 1: `"chung"` (exact word lost in Explorer field log `tsf-19676.log`).
            for ch in "chung".chars() {
                service.feed_char_for_test(&ctx, &comp_sink, ch);
            }
            assert_eq!(
                key_sink
                    .OnTestKeyDown(&ctx, WPARAM(VK_RETURN), LPARAM(0))
                    .expect("OnTestKeyDown Return while composing"),
                BOOL(1)
            );
            assert_eq!(
                key_sink
                    .OnTestKeyDown(&ctx, WPARAM(VK_TAB), LPARAM(0))
                    .expect("OnTestKeyDown Tab while composing"),
                BOOL(1)
            );

            service.commit_open_composition_sync(&ctx, comp_sink.clone());
            assert_eq!(store.text_string(), "chung");
            assert_eq!(
                key_sink
                    .OnTestKeyDown(&ctx, WPARAM(VK_RETURN), LPARAM(0))
                    .expect("replayed Return after commit"),
                BOOL(0),
                "replayed Return must see composing=false and pass straight to Explorer"
            );
            assert_eq!(
                key_sink
                    .OnTestKeyDown(&ctx, WPARAM(VK_TAB), LPARAM(0))
                    .expect("replayed Tab after commit"),
                BOOL(0)
            );

            // Case 2: Shorthand `"vn"` -> `"Việt Nam"` on transitory Enter/Tab commit.
            store.clear_text();
            for ch in "vn".chars() {
                service.feed_char_for_test(&ctx, &comp_sink, ch);
            }
            service.commit_open_composition_sync(&ctx, comp_sink.clone());
            assert_eq!(store.text_string(), "Việt Nam");
        }

        // Case 3: VNI shape-inferred `"nhat6"` -> open `"nhât"`, boundary-repaired
        // back to `"nhat6"` on transitory Enter/Tab commit.
        store.clear_text();
        let vni_service: ComObject<TextService> = TextService::new_for_test(
            VietnameseEngine::new_with_macros(VietnameseMode::VNI, empty_macro_store()),
            tsf.client_id,
        )
        .into_object();
        let vni_sink: ITfCompositionSink = vni_service.to_interface();
        for ch in "nhat6".chars() {
            vni_service.feed_char_for_test(&ctx, &vni_sink, ch);
        }
        assert_eq!(store.text_string(), "nhât");
        vni_service.commit_open_composition_sync(&ctx, vni_sink);
        assert_eq!(store.text_string(), "nhat6");

        // SAFETY: Balances `dm.Push(&ctx)` in `create_store_context`.
        unsafe {
            let _ = dm.Pop(0);
        }
    }

    #[test]
    fn native_non_transitory_tsf_context_does_not_eat_enter_or_tab() {
        let _com = ComStaGuard::init();
        let tsf = ThreadMgrGuard::activate();
        let (dm, ctx, store) = create_store_context(&tsf, false, HWND::default());

        assert!(
            !is_transitory_context(&ctx),
            "native TSF context must not report TF_SS_TRANSITORY"
        );

        let service: ComObject<TextService> = TextService::new_for_test(
            VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store()),
            tsf.client_id,
        )
        .into_object();
        let comp_sink: ITfCompositionSink = service.to_interface();
        let key_sink: ITfKeyEventSink = service.to_interface();

        for ch in "vn".chars() {
            service.feed_char_for_test(&ctx, &comp_sink, ch);
        }
        assert_eq!(store.text_string(), "vn");

        // SAFETY: `key_sink`, `ctx`, and `dm` are live COM interfaces on this STA thread.
        unsafe {
            assert_eq!(
                key_sink
                    .OnTestKeyDown(&ctx, WPARAM(VK_RETURN), LPARAM(0))
                    .expect("OnTestKeyDown Return on native context"),
                BOOL(0),
                "native TSF hosts (Word/Notepad/Chrome/VS Code) must receive Enter directly"
            );
            assert_eq!(
                store.text_string(),
                "Việt Nam",
                "native TSF OnTestKeyDown finalizes synchronously (including boundary_repair)"
            );
            assert_eq!(
                key_sink
                    .OnTestKeyDown(&ctx, WPARAM(VK_TAB), LPARAM(0))
                    .expect("OnTestKeyDown Tab on native context"),
                BOOL(0)
            );
            let _ = dm.Pop(0);
        }
    }

    #[test]
    fn on_set_focus_loss_finalizes_synchronously_with_boundary_repair() {
        let _com = ComStaGuard::init();
        let tsf = ThreadMgrGuard::activate();
        let (dm_prev, ctx_prev, store_prev) = create_store_context(&tsf, false, HWND::default());

        let service: ComObject<TextService> = TextService::new_for_test(
            VietnameseEngine::new_with_macros(VietnameseMode::Telex, vn_macro_store()),
            tsf.client_id,
        )
        .into_object();
        let comp_sink: ITfCompositionSink = service.to_interface();
        let tm_sink: ITfThreadMgrEventSink = service.to_interface();

        for ch in "vn".chars() {
            service.feed_char_for_test(&ctx_prev, &comp_sink, ch);
        }
        assert_eq!(store_prev.text_string(), "vn");

        // Passing `None` for `pdimfocus` simulates focus leaving the composing
        // document without touching `transport_claim::publish`.
        // SAFETY: `tm_sink` and `dm_prev` are live COM interfaces on this STA thread.
        unsafe {
            tm_sink
                .OnSetFocus(None, Some(&dm_prev))
                .expect("ITfThreadMgrEventSink::OnSetFocus");
            assert_eq!(
                store_prev.text_string(),
                "Việt Nam",
                "OnSetFocus must finalize synchronously with boundary_repair before control closes"
            );
            let _ = dm_prev.Pop(0);
        }
    }

    #[test]
    fn global_method_compartment_round_trips_vt_i4_on_live_thread_mgr() {
        use buttre_platform::platforms::windows::tsf::text_service::switching;

        let _com = ComStaGuard::init();
        let tsf = ThreadMgrGuard::activate();
        let original = switching::read_method(&tsf.tm);

        switching::write_method(&tsf.tm, tsf.client_id, "vni")
            .expect("global method compartment must accept VT_I4");
        assert_eq!(switching::read_method(&tsf.tm).as_deref(), Some("vni"));

        switching::write_method(&tsf.tm, tsf.client_id, "nom")
            .expect("global method compartment must update VT_I4");
        assert_eq!(switching::read_method(&tsf.tm).as_deref(), Some("nom"));

        // Restore previous session state so the test does not disturb the desktop.
        let restore = original.as_deref().unwrap_or("telex");
        let _ = switching::write_method(&tsf.tm, tsf.client_id, restore);
    }
}
