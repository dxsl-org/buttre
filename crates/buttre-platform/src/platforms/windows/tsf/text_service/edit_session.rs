// SPDX-License-Identifier: GPL-3.0-only
// Edit Sessions for TSF Text Modification
//
// **Tests**: Integration tests for this module are located in `crates/buttre-platform/tests/platform_windows_tsf_tests.rs`.
//
// Based on windows-chewing-tsf approach (4 edit sessions instead of 6)

use std::cell::Cell;
use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::ops::Deref;
use std::ptr;
use std::rc::Rc;

use tracing::{debug, error, warn};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::{
    IsWindow, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
};

/// Helper function to set selection in a context
///
/// This is used by all edit sessions to position the cursor
fn set_selection(
    context: &ITfContext,
    ec: u32,
    range: ITfRange,
    active_sel_end: TfActiveSelEnd,
) -> Result<()> {
    let mut selections = [TF_SELECTION::default(); 1];
    selections[0].range = ManuallyDrop::new(Some(range));
    selections[0].style.ase = active_sel_end;
    selections[0].style.fInterimChar = BOOL(0);

    let result = unsafe { context.SetSelection(ec, &selections) };

    // Cleanup
    let [TF_SELECTION { range, .. }] = selections;
    let _ = ManuallyDrop::into_inner(range);

    result
}

/// Edit Session 0: Where is the composition on screen?
///
/// `ITfContextView::GetTextExt` needs a REAL edit cookie. Calling it with a
/// made-up one (a literal `0` was here before) fails in every application, so
/// the candidate panel silently fell back to a fixed screen position and
/// appeared far away from the text being typed.
///
/// Requested `TF_ES_SYNC | TF_ES_READ` first: the answer is needed before the
/// panel is placed. A host that refuses the synchronous lock gets the same
/// session deferred, with `move_window` set: it then moves the already-shown
/// panel when it runs, instead of leaving it at a fallback position.
#[implement(ITfEditSession)]
pub struct QueryTextExt {
    context: ITfContext,
    /// The composition's range; `None` measures the caret (default
    /// selection) instead — the composition may not exist yet on the first
    /// key of a word, because it is started by an asynchronous session.
    range: Option<ITfRange>,
    /// Filled in by [`ITfEditSession_Impl::DoEditSession`]; left `None` when
    /// the view cannot report an extent (some hosts return a clipped or empty
    /// rect while scrolling).
    out: Rc<Cell<Option<RECT>>>,
    /// Window to move under the measured text, for the deferred case.
    move_window: Option<HWND>,
}

impl QueryTextExt {
    pub fn new(
        context: ITfContext,
        range: Option<ITfRange>,
        out: Rc<Cell<Option<RECT>>>,
        move_window: Option<HWND>,
    ) -> Self {
        Self {
            context,
            range,
            out,
            move_window,
        }
    }
}

impl ITfEditSession_Impl for QueryTextExt_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        // SAFETY: `ec` is the cookie TSF granted for this session, and
        // `context`/`range` are the interfaces handed to the constructor.
        unsafe {
            let range = match &self.this.range {
                Some(range) => range.clone(),
                None => {
                    let mut selection = [TF_SELECTION::default(); 1];
                    let mut fetched = 0u32;
                    self.this.context.GetSelection(
                        ec,
                        TF_DEFAULT_SELECTION,
                        &mut selection,
                        &mut fetched,
                    )?;
                    let [TF_SELECTION { range, .. }] = selection;
                    match ManuallyDrop::into_inner(range) {
                        Some(range) if fetched > 0 => range,
                        _ => return Ok(()),
                    }
                }
            };
            // The view comes from `GetActiveView`: an `ITfContext` is not an
            // `ITfContextView`, and querying it for one fails in every host —
            // which is what kept the panel at its fallback position.
            let view = self.this.context.GetActiveView()?;
            let mut rect = RECT::default();
            let mut clipped = BOOL(0);
            view.GetTextExt(ec, &range, &mut rect, &mut clipped)?;
            // An all-zero rect means the host had nothing to report (caret
            // scrolled out of view). Treat it as "unknown" so the caller keeps
            // its previous position instead of jumping to the screen corner.
            if rect.left == 0 && rect.top == 0 && rect.right == 0 && rect.bottom == 0 {
                debug!("GetTextExt reported an empty rect");
                return Ok(());
            }
            self.this.out.set(Some(rect));
            if let Some(window) = self.this.move_window {
                if IsWindow(Some(window)).as_bool() {
                    let _ = SetWindowPos(
                        window,
                        None,
                        rect.left,
                        rect.bottom + PANEL_GAP,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
        }
        Ok(())
    }
}

/// Pixels between the measured text and the candidate panel below it.
pub const PANEL_GAP: i32 = 2;

/// How [`CommitText`] combines its text with an open composition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitMode {
    /// The composition's text becomes the committed text — a confirmed word
    /// (possibly with its separator) supersedes whatever was on screen.
    Replace,
    /// The committed text goes after what the composition already shows.
    Append,
}

/// Edit Session 1: Commit finished text through a composition.
///
/// Committed text — a confirmed word, a separator, a chosen Nôm character —
/// always reaches the document as a composition that is ended, never as a
/// bare `InsertTextAtSelection`. Applications on the IMM32 compatibility
/// layer (Qt, so Telegram) only receive text as a composition RESULT: ending
/// the word and then inserting the space outside any composition, within one
/// document lock, made them drop the word — it vanished on every space.
///
/// Done in ONE session so that starting, writing and ending cannot be split
/// apart: with separate sessions, a deferred start left the caller unable to
/// tell whether there was a composition to end (see `TextService::commit_text`).
#[implement(ITfEditSession)]
pub struct CommitText {
    context: ITfContext,
    /// The shared slot, read when the session RUNS: a composition started by
    /// a still-queued `SetCompositionString` is only there by then.
    slot: Composition,
    /// The composition open when the session was requested, already taken out
    /// of the slot by the caller.
    captured: Option<ITfComposition>,
    composition_sink: ITfCompositionSink,
    text: HSTRING,
    mode: CommitMode,
    /// UTF-16 units the application already committed from a composition
    /// that died without telling us — the recovery case of
    /// [`SetCompositionString`]. A [`CommitMode::Replace`] with no open
    /// composition overwrites them instead of repeating the word after them.
    recover: usize,
}

impl CommitText {
    pub fn new(
        context: ITfContext,
        slot: Composition,
        captured: Option<ITfComposition>,
        composition_sink: ITfCompositionSink,
        text: HSTRING,
        mode: CommitMode,
        recover: usize,
    ) -> Self {
        Self {
            context,
            slot,
            captured,
            composition_sink,
            text,
            mode,
            recover,
        }
    }
}

impl ITfEditSession_Impl for CommitText_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        debug!(
            "CommitText::DoEditSession - ec={}, mode={:?}",
            ec, self.this.mode
        );
        let open = self.this.captured.clone().or_else(|| self.this.slot.take());

        // SAFETY: `ec` is the read/write cookie TSF granted for this session;
        // every interface was handed to the constructor by the text service.
        unsafe {
            let composition = match open {
                Some(composition) => composition,
                None => {
                    let insert_at_selection: ITfInsertAtSelection = self.this.context.cast()?;
                    let range =
                        insert_at_selection.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[])?;
                    if self.this.mode == CommitMode::Replace && self.this.recover > 0 {
                        let mut moved = 0;
                        range.ShiftStart(
                            ec,
                            -(self.this.recover as i32),
                            &mut moved,
                            ptr::null(),
                        )?;
                    }
                    let context_composition: ITfContextComposition = self.this.context.cast()?;
                    context_composition.StartComposition(ec, &range, &self.this.composition_sink)?
                }
            };

            // Written as one fallible step so the composition is ended on
            // every path: one left open after a failed write would swallow the
            // next word into it.
            let write = || -> Result<()> {
                let range = composition.GetRange()?;
                match self.this.mode {
                    CommitMode::Replace => range.SetText(ec, 0, &self.this.text)?,
                    CommitMode::Append => {
                        let tail = range.Clone()?;
                        tail.Collapse(ec, TF_ANCHOR_END)?;
                        tail.SetText(ec, 0, &self.this.text)?;
                        // Keep the appended text INSIDE the composition, so it
                        // is part of the result the application receives.
                        composition.ShiftEnd(ec, &tail)?;
                    }
                }

                let range = composition.GetRange()?;
                match self.this.context.GetProperty(&GUID_PROP_ATTRIBUTE) {
                    Ok(attribute) => {
                        if let Err(error) = attribute.Clear(ec, &range) {
                            error!("Failed to clear display attribute: {}", error);
                        }
                    }
                    Err(error) => error!("Failed to get display-attribute property: {}", error),
                }

                let end = range.Clone()?;
                end.Collapse(ec, TF_ANCHOR_END)?;
                composition.ShiftStart(ec, &end)?;
                set_selection(&self.this.context, ec, end, TF_AE_END)
            };
            let written = write();
            composition.EndComposition(ec)?;
            written?;
        }
        debug!("CommitText::DoEditSession - completed");
        Ok(())
    }
}

use super::composition::{Composition, PendingComposition};

/// Edit Session 2: Set Composition String
///
/// This combines Start + Update + InlinePreedit from Weasel
/// Handles both starting new composition and updating existing one
#[implement(ITfEditSession)]
pub struct SetCompositionString {
    context: ITfContext,
    composition: Composition,
    composition_sink: ITfCompositionSink,
    da_atom: VARIANT,
    pending: Rc<RefCell<PendingComposition>>,
}

impl SetCompositionString {
    pub fn new(
        context: ITfContext,
        composition: Composition,
        composition_sink: ITfCompositionSink,
        da_atom: VARIANT,
        pending: Rc<RefCell<PendingComposition>>,
    ) -> Self {
        debug!("Creating SetCompositionString edit session");
        Self {
            context,
            composition,
            composition_sink,
            da_atom,
            pending,
        }
    }
}

impl ITfEditSession_Impl for SetCompositionString_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        debug!("SetCompositionString::DoEditSession - ec={}", ec);

        // SAFETY:
        // 1. Called by TSF framework with valid edit cookie (ec)
        // 2. All context casts are safe - same COM object, different interfaces
        // 3. InsertTextAtSelection with TF_IAS_QUERYONLY just queries, doesn't modify
        // 4. StartComposition creates a composition with proper lifetime management
        // 5. SetText, SetValue, and other methods use edit cookie for synchronization
        // 6. ptr::null() for ShiftEnd/ShiftStart is valid (null GUID pointer)
        // 7. All COM methods check for errors with ?
        unsafe {
            // 1. Start composition if not already started
            if !self.this.composition.is_started() {
                // Recovery mode (Chrome-omnibox class): the app terminated our
                // previous composition while its chars were already committed to
                // the document. `previous_length` (char count) is how many chars
                // the app committed. We shift the current selection back by that
                // amount and overwrite in place, rather than starting a fresh
                // composition at the current caret — which would insert the
                // transformed char *after* the already-committed chars ("dđ").
                let previous_length = self.this.pending.borrow().previous_length;
                if previous_length > 0 {
                    debug!(
                        "Recovery: replacing {} committed chars without composition",
                        previous_length
                    );

                    let mut sel_buf = [TF_SELECTION::default(); 1];
                    let mut sel_len = 0u32;
                    let sel_ok = self.this.context.GetSelection(
                        ec,
                        TF_DEFAULT_SELECTION,
                        &mut sel_buf,
                        &mut sel_len,
                    );

                    // NOTE: every fallible COM call below is checked with
                    // `.is_ok()`/`if let Ok` rather than `?` — `?` would
                    // return from `DoEditSession` before the COM-reference
                    // cleanup two lines down runs, leaking `sel_buf`'s
                    // `ITfRange` on any failure (review MED).
                    let mut recovery_ok = false;
                    if sel_ok.is_ok() && sel_len > 0 {
                        if let Some(cur_range) = sel_buf[0].range.deref().as_ref() {
                            if let Ok(replace_range) = cur_range.Clone() {
                                let mut moved = 0i32;
                                // Extend backwards to cover the committed chars.
                                let _ = replace_range.ShiftStart(
                                    ec,
                                    -(previous_length as i32),
                                    &mut moved,
                                    ptr::null(),
                                );
                                let text_set = {
                                    let pending = self.this.pending.borrow();
                                    replace_range.SetText(ec, 0, &pending.text).is_ok()
                                };
                                if text_set
                                    && replace_range.Collapse(ec, TF_ANCHOR_END).is_ok()
                                    && set_selection(
                                        &self.this.context,
                                        ec,
                                        replace_range,
                                        TF_AE_END,
                                    )
                                    .is_ok()
                                {
                                    recovery_ok = true;
                                }
                            }
                        }
                    }

                    // Release the selection's COM reference — always reached,
                    // since no `?` runs above.
                    let [TF_SELECTION { range, .. }] = sel_buf;
                    let _ = ManuallyDrop::into_inner(range);

                    if recovery_ok {
                        debug!("Recovery: completed successfully");
                        return Ok(());
                    }
                    // Recovery failed — fall through to start a fresh composition.
                }

                debug!("Starting new composition");

                let context_composition: ITfContextComposition = self.this.context.cast()?;
                let insert_at_selection: ITfInsertAtSelection = self.this.context.cast()?;

                // Get insertion point
                let range = insert_at_selection.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[])?;

                // Start composition
                // Note: MS docs say pSink is optional, but it fails if NULL
                let composition = context_composition.StartComposition(
                    ec,
                    &range,
                    &self.this.composition_sink,
                )?;

                self.this.composition.set(composition);
                debug!("Composition started successfully");
            }

            // 2. Update composition text and cursor
            if let Some(composition) = self.this.composition.get() {
                let pending = self.this.pending.borrow();
                debug!(
                    "Updating composition: text={}, cursor={}",
                    pending.text, pending.cursor
                );

                // Get composition range.
                //
                // Failure here means the composition is DEAD — ended by the
                // application, or by us without clearing the slot. Drop it so
                // the next keystroke starts a fresh one instead of retrying a
                // corpse forever: that exact state once silenced the text
                // service after its first word, and because this was a bare
                // `?` it did so without logging a single line.
                let range = match composition.GetRange() {
                    Ok(range) => range,
                    Err(error) => {
                        warn!("Composition is stale ({error}) — dropping it so the next key restarts one");
                        self.this.composition.clear();
                        return Err(error);
                    }
                };

                // Set composition text
                if let Err(error) = range.SetText(ec, 0, &pending.text) {
                    error!("Failed to set composition text: {}", error);
                    return Err(error);
                }

                // Set display attribute (underline, etc.)
                match self.this.context.GetProperty(&GUID_PROP_ATTRIBUTE) {
                    Ok(disp_attr_prop) => {
                        if let Err(error) = disp_attr_prop.SetValue(ec, &range, &self.this.da_atom)
                        {
                            error!("Failed to set display attribute: {}", error);
                            // Non-fatal, continue
                        }
                    }
                    Err(error) => error!("Failed to get display-attribute property: {}", error),
                }

                // Set cursor position: collapse to start, shift end forward by cursor chars,
                // then shift start to match end so we get a zero-width range at the cursor.
                // Use the actual 'moved' value from ShiftEnd so ShiftStart never overshoots.
                //
                // Every step is logged on failure: the text is already in the
                // document by now, so a silent bail here leaves the caret
                // wrong with nothing to explain it.
                let place_cursor = || -> Result<()> {
                    let cursor_range = range.Clone()?;
                    let mut moved = 0;
                    cursor_range.Collapse(ec, TF_ANCHOR_START)?;
                    cursor_range.ShiftEnd(ec, pending.cursor as i32, &mut moved, ptr::null())?;
                    let end_offset = moved;
                    cursor_range.ShiftStart(ec, end_offset, &mut moved, ptr::null())?;
                    set_selection(&self.this.context, ec, cursor_range, TF_AE_END)
                };
                if let Err(error) = place_cursor() {
                    error!("Failed to place the caret after the composition: {}", error);
                    return Err(error);
                }

                debug!("Composition updated successfully");
            }
        }

        Ok(())
    }
}

/// Edit Session 3: End Composition
///
/// Terminates the composition and commits the text
#[implement(ITfEditSession)]
pub struct EndComposition {
    context: ITfContext,
    composition: ITfComposition,
}

impl EndComposition {
    pub fn new(context: ITfContext, composition: ITfComposition) -> Self {
        debug!("Creating EndComposition edit session");
        Self {
            context,
            composition,
        }
    }
}

impl ITfEditSession_Impl for EndComposition_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        debug!("EndComposition::DoEditSession - ec={}", ec);

        // SAFETY:
        // 1. Called by TSF framework with valid edit cookie (ec)
        // 2. composition is a valid ITfComposition interface
        // 3. GetRange returns the composition's text range
        // 4. GetProperty retrieves display attribute property (GUID_PROP_ATTRIBUTE is valid)
        // 5. Clear, Collapse, ShiftStart, EndComposition all use ec for synchronization
        // 6. All COM methods check for errors with ?
        unsafe {
            let range = self.this.composition.GetRange()?;

            // 1. Clear display attribute
            let disp_attr_prop = self.this.context.GetProperty(&GUID_PROP_ATTRIBUTE)?;
            if let Err(error) = disp_attr_prop.Clear(ec, &range) {
                error!("Failed to clear display attribute: {}", error);
                // Non-fatal, continue
            }

            // 2. Collapse composition range to end
            let new_composition_start = range.Clone()?;
            new_composition_start.Collapse(ec, TF_ANCHOR_END)?;
            self.this
                .composition
                .ShiftStart(ec, &new_composition_start)?;

            // The caret is deliberately left where it is. Every writer already
            // put it at the end of the composition; when the composition ends
            // because the user clicked or moved elsewhere (`OnEndEdit`),
            // setting it here dragged the caret back to the word.

            // 3. End composition
            self.this.composition.EndComposition(ec)?;

            debug!("Composition ended successfully");
        }

        Ok(())
    }
}

/// Edit Session 4: Does the text just before the caret still read `expected`?
///
/// Asked synchronously (`TF_ES_SYNC | TF_ES_READ`) before a keystroke
/// continues a word whose composition is gone — see
/// `TextService::discard_orphaned_word`. `matches` is set only when the
/// selection is a collapsed caret and the `expected.len()` UTF-16 units in
/// front of it equal `expected` exactly; every other outcome leaves it false.
#[implement(ITfEditSession)]
pub struct TextBeforeCaret {
    context: ITfContext,
    expected: HSTRING,
    matches: Rc<Cell<bool>>,
}

impl TextBeforeCaret {
    pub fn new(context: ITfContext, expected: HSTRING, matches: Rc<Cell<bool>>) -> Self {
        Self {
            context,
            expected,
            matches,
        }
    }
}

impl ITfEditSession_Impl for TextBeforeCaret_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        // SAFETY: `ec` is the read cookie TSF granted for this session and
        // `context` is the interface handed to the constructor. The selection
        // range is moved out of its ManuallyDrop wrapper, so it is released
        // when this scope ends.
        unsafe {
            let mut selection = [TF_SELECTION::default(); 1];
            let mut fetched = 0u32;
            self.this.context.GetSelection(
                ec,
                TF_DEFAULT_SELECTION,
                &mut selection,
                &mut fetched,
            )?;
            let [TF_SELECTION { range, .. }] = selection;
            let Some(caret) = ManuallyDrop::into_inner(range).filter(|_| fetched > 0) else {
                return Ok(());
            };
            if !caret.IsEmpty(ec)?.as_bool() {
                return Ok(());
            }
            let expected: &[u16] = &self.this.expected;
            let Ok(want) = i32::try_from(expected.len()) else {
                return Ok(());
            };
            let mut moved = 0;
            caret.ShiftStart(ec, -want, &mut moved, ptr::null())?;
            if moved != -want {
                return Ok(());
            }
            let mut text = vec![0u16; expected.len()];
            let mut read = 0u32;
            caret.GetText(ec, 0, &mut text, &mut read)?;
            self.this
                .matches
                .set(read as usize == expected.len() && text == expected);
        }
        Ok(())
    }
}
