//! Keyboard - Main keyboard struct
//!
//! **Tests**: Integration tests for this module are located in `crates/buttre-core/tests/keyboard_tests.rs`.
//!
//! Uses buttre-engine pipeline for processing

use crate::state::learning::{LearningFile, LearningStore, PreferKind};
use crate::state::macros::MacroStore;
use crate::Action;
use buttre_engine::compose::{compose_closed, is_last_event_undo, ComposeOpts, Validator};
use buttre_engine::pipeline::validation::{is_attested_overlay, SyllableStructure};
use buttre_engine::pipeline::{PipelineConfig, PipelineExecutor};
use buttre_engine::types::Action as EngineAction;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};

/// How many words the editable rolling window keeps (current + N-1 previous).
/// 3 = current word + 2 words back (matches "fix 1–2 previous words").
const MAX_WINDOW_WORDS: usize = 3;
/// Safety cap on the window's raw length (bounds recompute cost).
const MAX_WINDOW_RAW: usize = 64;

/// Backspace deletion granularity (event-sourcing-completion Phase 4).
///
/// `Grapheme` (default): delete the last DISPLAYED character — search for the
/// raw-key subset that recomputes to that shorter display. Unchanged existing
/// behavior (`backspace_multiword`/`backspace_legacy`).
///
/// `Raw`: delete the last RAW KEYSTROKE and recompute from what remains — the
/// trivially-correct inverse operation in an event-sourced buffer (no search
/// needed). Trade-off: can delete more or less than one visible grapheme
/// (undoing a tone key removes only the accent, for example) — that's the
/// whole point of the mode, for users who think in keystrokes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackspaceMode {
    #[default]
    Grapheme,
    Raw,
}

impl BackspaceMode {
    /// Parse from the persisted `Settings::backspace_mode` string. Unknown or
    /// missing values fall back to `Grapheme` — a corrupt/foreign
    /// settings.toml must never disable the safe default.
    pub fn from_settings_str(s: &str) -> Self {
        match s {
            "raw" => Self::Raw,
            _ => Self::Grapheme,
        }
    }
}

/// One toggle event's learning signal (event-sourcing-completion Phase 4,
/// consumed by Phase 5): the raw keystrokes of the toggled word and which
/// direction the user chose. A user toggling `rết` → `reset` is the
/// strongest possible preference signal — Phase 5's collector drains these
/// via `Keyboard::drain_toggle_signals`. NOT implemented here; this type only
/// carries the signal so the seam exists without pulling learning logic into
/// this phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToggleSignal {
    /// The word's raw keystrokes, original case, as typed.
    pub raw_sequence: String,
    /// `true` if the user chose the literal(raw) projection, `false` for
    /// compose(raw).
    pub literal: bool,
}

/// Main keyboard struct
pub struct Keyboard {
    /// Pipeline executor from buttre-engine (used as a per-word compose helper
    /// in multi-word mode, or as the live engine in legacy/Nôm mode).
    executor: PipelineExecutor,

    /// Current displayed text the engine is tracking.
    buffer: String,

    /// Multi-word rolling-window mode (Telex/VNI).  When false (Nôm / native
    /// scripts), the legacy per-keystroke executor path is used unchanged.
    multiword: bool,

    /// Live window raw keystrokes (original case), including separators.
    /// Spans the last `MAX_WINDOW_WORDS` words — the editable region.
    raw: Vec<char>,

    /// Frozen display prefix: words that scrolled out of the window.  Never
    /// recomputed; only a common-prefix anchor for the screen diff.
    committed: String,

    /// Word-freezing toggle map (event-sourcing-completion Phase 4): raw
    /// char-index (exclusive end offset, i.e. the key a word run ends at) →
    /// `true` (render literal(raw), case-preserved) or `false` (render
    /// compose(raw) with `closed=true` — the word is closed BY the toggle,
    /// per P3's boundary-repair projection). A toggle also forces a word
    /// boundary at that offset even without a real separator character, so
    /// `word_runs`/`compose_window` split the run there — see their docs.
    /// Absent entries render via the normal (untouched) open/closed logic.
    ///
    /// INVARIANT: every key must be a valid word-run end for the CURRENT
    /// `raw` (see `word_runs`); any raw mutation that isn't a pure append
    /// must clear or re-anchor entries so a stale offset never attaches to
    /// the wrong word (see `backspace_multiword`, `backspace_multiword_raw`,
    /// `scroll_out_overflow`, `reset`).
    toggle_map: HashMap<usize, bool>,

    /// Shorthand/gõ tắt expansion cache (`crate::state::macros`): raw
    /// char-index (exclusive end offset, same key space as `toggle_map`) →
    /// the expansion text to render for that closed word run. Populated by
    /// `expand_macros` for a newly-closed run whose raw exactly matches an
    /// enabled trigger; consulted by `compose_window` with LOWER precedence
    /// than `toggle_map` (a `Ctrl+Shift+Z` toggle always wins — see
    /// `compose_window`'s doc), so reverting an expansion needs no special
    /// casing in `toggle_last_word`.
    ///
    /// Same INVARIANT as `toggle_map` and mirrored at every one of its
    /// mutation sites (`backspace_multiword`, `backspace_multiword_raw`,
    /// `scroll_out_overflow`, `reset`) for the identical reason: any raw
    /// mutation that isn't a pure append can renumber offsets, so a stale
    /// entry must never attach to the wrong word.
    macro_map: HashMap<usize, String>,

    /// Shorthand/gõ tắt store handle (read-only at this layer — see
    /// `crate::state::macros`'s module doc). `None` (the `Keyboard::new`
    /// default) until `set_macros` is called; every consultation path is
    /// then a no-op, byte-identical to `Settings::shorthand == false`. The
    /// platform layer gates calling `set_macros` at all on that setting.
    macros: Option<Arc<Mutex<MacroStore>>>,

    /// Pending learning signals for Phase 5's collector (see `ToggleSignal`).
    /// Only ever appended to by `toggle_last_word`; drained externally.
    toggle_signals: Vec<ToggleSignal>,

    /// Composition-mode word toggle (`toggle-composition-tsf`): `true` while
    /// the OPEN composition is frozen to its literal keystrokes by
    /// [`Self::toggle_composition`].
    ///
    /// The composition backends (TSF) run `process_legacy`, which has no
    /// `raw`/`toggle_map` window to key a per-word decision off — the whole
    /// state for the current word lives in the executor. So the flag is a
    /// single bool scoped to the word being composed, and it is cleared the
    /// moment that word ends (`ConfirmComposition`, or any [`Self::reset`]):
    /// the next word starts composed again, mirroring the multiword rule that
    /// a toggle freezes only the word it was pressed on.
    composition_literal: bool,

    /// Backspace deletion granularity (event-sourcing-completion Phase 4).
    /// Set from `Settings::backspace_mode` by the platform layer via
    /// `set_backspace_mode` — `Keyboard::new` always starts at the engine
    /// default (`Grapheme`) because `PipelineConfig` has no app-settings
    /// concept of its own.
    backspace_mode: BackspaceMode,

    /// Input method identifier (e.g. `"telex"`, `"vni"`) — captured at
    /// construction time since `config` is moved into the executor.
    /// Event-sourcing-completion Phase 5: scopes personal-learning
    /// records/snapshots per method (`LearningStore::record_pref`/
    /// `snapshot_for_method` are both method-keyed, so Telex/VNI never share
    /// a preference for the same raw sequence).
    method: String,

    /// A `Keyboard`-owned copy of the compose options the LIVE executor's
    /// compose stage derives from the same `PipelineConfig` (event-sourcing-
    /// completion Phase 5). `None` for non-Vietnamese-validator configs
    /// (native scripts, Hmong/Custom) — there is no attested-syllable table
    /// to learn against, mirroring `PipelineExecutor::boundary_repair_opts`'s
    /// own gate.
    ///
    /// Exists so the word-commit collector below can call
    /// `buttre_engine::compose::{compose_closed, is_last_event_undo}`
    /// directly, through the engine's PUBLIC API, without a new accessor
    /// into `PipelineExecutor`'s private state. Kept in sync with the live
    /// executor's own learning snapshot by `apply_learning_snapshot` — both
    /// must see the SAME `user_attested`/`raw_prefs` data, or the collector's
    /// notion of "already attested" could silently diverge from what the
    /// pipeline actually renders.
    compose_opts: Option<ComposeOpts>,

    /// Personal-learning store handle (event-sourcing-completion Phase 5).
    /// `None` (the `Keyboard::new` default) until `set_learning` is called —
    /// every collection/refresh path below is then a no-op, byte-identical
    /// to pre-Phase-5 behavior. The platform layer gates calling
    /// `set_learning` at all on `Settings::learning_enabled`.
    learning: Option<LearningHandle>,
    /// AltGr / Shift+AltGr glyphs by (US-layout key, shift), read from the
    /// config's `"A-"` / `"A-S-"` rules. Never composed from typed chars —
    /// see [`Self::altgr_text`].
    altgr: HashMap<(char, bool), String>,
    /// Punctuation triggers of pair rules (Tây Nguyên `^`, `` ` ``): part of
    /// the word when they follow a word character — see
    /// [`Self::is_window_separator`].
    symbol_triggers: HashSet<char>,
    /// Nôm next-word suggestions: the text committed so far in the current
    /// compound while its suggestion list is showing (set by
    /// [`Self::accept_candidate`]). Any key the keyboard processes, a
    /// backspace, or a reset ends it.
    next_word: Option<String>,
}

/// Bundles the shared personal-learning store with its off-thread save
/// channel (event-sourcing-completion Phase 5) — see `Keyboard::
/// set_learning`. Both halves are cheap to clone (`Arc`/`mpsc::Sender`), so
/// the collector can release its borrow of `self.learning` before taking
/// `&mut self` again for the snapshot refresh.
#[derive(Clone)]
struct LearningHandle {
    store: Arc<Mutex<LearningStore>>,
    save_tx: Sender<LearningFile>,
}

impl Keyboard {
    /// Create a new keyboard from pipeline config
    pub fn new(config: PipelineConfig) -> anyhow::Result<Self> {
        // Multi-word editing applies to phonetic Latin methods (Telex/VNI/VIQR)
        // on the HOOK backend (Commit/Replace).  Excluded: TSF composition mode
        // (use_composition — it emits UpdateComposition and the IME owns the
        // composition span), Nôm (dictionary lookup), and native scripts.
        let multiword = !config.native_script_mode
            && !config.enable_lookup
            && config.name != "nom"
            && !config.pipeline.use_composition;

        // Captured BEFORE `config` moves into the executor below (event-
        // sourcing-completion Phase 5) — see `method`/`compose_opts`'s docs.
        let method = config.name.clone();
        let compose_opts = {
            let opts = ComposeOpts::from_config(&config);
            (opts.validator == Validator::Vietnamese).then_some(opts)
        };

        let altgr = altgr_layers(&config);
        let symbol_triggers = config.symbol_triggers();

        // Create executor directly from config
        let executor = PipelineExecutor::new(config);

        Ok(Self {
            executor,
            buffer: String::new(),
            multiword,
            raw: Vec::new(),
            committed: String::new(),
            toggle_map: HashMap::new(),
            macro_map: HashMap::new(),
            macros: None,
            toggle_signals: Vec::new(),
            composition_literal: false,
            backspace_mode: BackspaceMode::default(),
            method,
            compose_opts,
            learning: None,
            altgr,
            symbol_triggers,
            next_word: None,
        })
    }

    /// The glyph(s) this keyboard types for `key` (the US-layout key, e.g.
    /// `'k'`, `'1'`, `';'`) pressed with AltGr — or Shift+AltGr when `shift`.
    /// `None` when the layer has no entry: the host then treats the press as
    /// an ordinary Alt combo.
    pub fn altgr_text(&self, key: char, shift: bool) -> Option<&str> {
        self.altgr.get(&(key, shift)).map(String::as_str)
    }

    /// Inject the personal-learning store + off-thread save channel
    /// (event-sourcing-completion Phase 5). Callers gate calling this AT ALL
    /// on `Settings::learning_enabled` — never calling it (the
    /// `Keyboard::new` default) is what makes learning byte-identical to no
    /// store: `self.learning` stays `None` and every collection/refresh path
    /// below no-ops. See `buttre-platform/src/shared/input/keyboard_manager.rs`,
    /// the only caller, which re-injects on every method switch (a fresh
    /// `Keyboard` instance starts with no handle, same as `backspace_mode`).
    ///
    /// Immediately refreshes the compose snapshot from `store`'s CURRENT
    /// state (`LearningStore::snapshot_for_method`) so a freshly loaded
    /// store applies from the very next keystroke — the Combined Contract's
    /// "boundary only" rule governs when NEW signals are COLLECTED, not this
    /// one-time hand-off at construction/method-switch time.
    pub fn set_learning(
        &mut self,
        store: Arc<Mutex<LearningStore>>,
        save_tx: Sender<LearningFile>,
    ) {
        let snapshot = {
            let guard = store.lock().unwrap_or_else(PoisonError::into_inner);
            guard.snapshot_for_method(&self.method)
        };
        self.apply_learning_snapshot(snapshot);
        self.learning = Some(LearningHandle { store, save_tx });
    }

    /// Detach the personal-learning store and clear the live snapshot — the
    /// runtime counterpart of never calling [`Self::set_learning`]: after
    /// this, collection, snapshot refresh, and pref/overlay consultation all
    /// no-op, byte-identical to a keyboard built with learning disabled.
    /// Used by the tray's live "Học thông minh" toggle.
    pub fn clear_learning(&mut self) {
        self.learning = None;
        self.apply_learning_snapshot(buttre_engine::compose::LearningSnapshot::default());
    }

    /// Wire the shorthand/gõ tắt store (`Settings::shorthand`-gated, mirrors
    /// `set_learning`'s gating). Unlike learning, there is no snapshot to
    /// push and no save channel — the store is read-only at this layer (see
    /// `crate::state::macros`'s module doc); the config window/hand-edit is
    /// the only writer, picked up by the platform layer's file watcher
    /// replacing this same `Arc`'s contents.
    ///
    /// Clears `macro_map`: the platform layer calls this again on every
    /// hand-edit reload (a fresh `Arc` with new contents, same call), and an
    /// already-expanded entry in the window must re-resolve against the NEW
    /// store rather than keep rendering whatever the OLD store produced —
    /// otherwise an edited/removed trigger's expansion would stick around
    /// stale until the word scrolls out.
    pub fn set_macros(&mut self, store: Arc<Mutex<MacroStore>>) {
        self.macros = Some(store);
        self.macro_map.clear();
    }

    /// Unwire shorthand — the runtime counterpart of never calling
    /// [`Self::set_macros`]: `expand_macros` becomes a no-op, byte-identical
    /// to `Settings::shorthand == false`. Also clears any already-expanded
    /// entries so a mid-session disable doesn't leave stale expansions
    /// rendering from a map that can no longer be refreshed.
    pub fn clear_macros(&mut self) {
        self.macros = None;
        self.macro_map.clear();
    }

    /// Apply `Settings::strict_spelling` (see its doc for the user-facing
    /// contract). Dual-write for the same reason as
    /// [`Self::apply_learning_snapshot`]: the learning collector composes
    /// directly against this `Keyboard`'s own `compose_opts` copy, so it
    /// must agree with the live pipeline on what counts as a plausible
    /// syllable, or collection and display could silently diverge.
    pub fn set_strict_spelling(&mut self, strict: bool) {
        if let Some(opts) = self.compose_opts.as_mut() {
            opts.strict_spelling = strict;
        }
        self.executor.set_strict_spelling(strict);
    }

    /// Push a fresh learning snapshot to both the live executor's compose
    /// stage AND this `Keyboard`'s own `compose_opts` copy (event-sourcing-
    /// completion Phase 5) — mirrors `PipelineExecutor::
    /// set_learning_snapshot`'s own "single consult point" requirement: the
    /// collector below calls `compose_closed`/`is_last_event_undo` directly
    /// against `compose_opts`, so it must see the SAME data the live
    /// pipeline does, or the two could silently diverge on what counts as
    /// attested/preferred.
    fn apply_learning_snapshot(&mut self, snapshot: buttre_engine::compose::LearningSnapshot) {
        if let Some(opts) = self.compose_opts.as_mut() {
            opts.user_attested = snapshot.user_attested.clone();
            opts.raw_prefs = snapshot.raw_prefs.clone();
        }
        self.executor.set_learning_snapshot(snapshot);
    }

    /// Remove and return every pending toggle signal (event-sourcing-
    /// completion Phase 4 seam, `ToggleSignal`) whose raw sequence exactly
    /// matches `word_raw` — the just-committed word's raw keys, same case.
    /// Toggling FREEZES a word (`toggle_last_word`'s doc: continued typing
    /// starts a NEW word), so its raw can never be mutated again before it
    /// scrolls out — an exact string match is therefore unambiguous.
    /// Non-matching signals (belonging to a DIFFERENT, still-in-window word)
    /// are left in place for a later commit.
    ///
    /// Called unconditionally at every word commit (event-sourcing-
    /// completion Phase 5), even when no learning store is wired — otherwise
    /// `toggle_signals` would grow unboundedly for a session that toggles
    /// words but never consumes the signal any other way.
    fn drain_matching_toggle_signals(&mut self, word_raw: &str) -> Vec<ToggleSignal> {
        let mut matched = Vec::new();
        self.toggle_signals.retain(|sig| {
            if sig.raw_sequence == word_raw {
                matched.push(sig.clone());
                false
            } else {
                true
            }
        });
        matched
    }

    /// Word-commit personal-learning collection (event-sourcing-completion
    /// Phase 5, Requirements (a)/(b)) — called ONCE per committed word from
    /// `scroll_out_overflow`, NEVER per keystroke (red-team M7: multiword
    /// replays the same window every keystroke, so collecting anywhere else
    /// would record the same event dozens of times).
    ///
    /// Ordering (Combined Contract: repair → collect → refresh): P3's
    /// word-boundary repair already ran inside `compose_window`'s call to
    /// `compose_one_word`, before the caller (`scroll_out_overflow`) reaches
    /// this — this function only collects signals and (last) refreshes the
    /// snapshot.
    ///
    /// Precedence: a P4 word toggle is the strongest, most deliberate signal
    /// for `word_raw` — when one (or more, if re-toggled before scrolling
    /// out) exists, it is recorded and nothing else is; recording an
    /// unrelated undo-shape/direct-typed guess for the SAME raw afterward
    /// could silently overwrite the user's explicit choice. Otherwise: a
    /// double-tap undo/toggle shape (`is_last_event_undo`) records nothing —
    /// the undo display re-derives deterministically from raw, and a Literal
    /// pref would replay raw-verbatim instead (see the branch comment);
    /// failing that, a clean direct-typed (no inferred marks,
    /// not gate-demoted, structurally valid, currently unattested) syllable
    /// feeds the overlay promotion counter (anti-feedback rule (i): an
    /// automatic demote is checked via `ComposeResult::demoted` and records
    /// NOTHING).
    fn collect_and_refresh_learning(&mut self, word_raw: &[char]) {
        if word_raw.is_empty() {
            return;
        }
        let word_str: String = word_raw.iter().collect();
        let toggles = self.drain_matching_toggle_signals(&word_str);

        let Some(handle) = self.learning.as_ref() else {
            return;
        };
        let Some(opts) = self.compose_opts.as_ref() else {
            return;
        };

        let has_trigger = opts.has_trigger_key(word_raw);
        let mut store = handle.store.lock().unwrap_or_else(PoisonError::into_inner);

        if !toggles.is_empty() {
            for sig in &toggles {
                let prefer = if sig.literal {
                    PreferKind::Literal
                } else {
                    PreferKind::Composed
                };
                // Record-replay invariant (ADR-0001): a Literal pref on an
                // undo-shaped raw can never replay ("yess" would render
                // "yes" via the lookup guard, not the literal the toggle
                // showed) — the honest record for this latest choice is no
                // pref at all, which also clears any stale opposite pref
                // instead of leaving it to win by default.
                if prefer == PreferKind::Literal && is_last_event_undo(word_raw, opts) {
                    store.remove_pref(&self.method, &word_str);
                } else {
                    store.record_pref(&self.method, &word_str, prefer, has_trigger);
                }
            }
        } else if is_last_event_undo(word_raw, opts) {
            // Deliberately record NOTHING. The display the user accepted here
            // is compose's own undo output ("yess" → "yes"), which re-derives
            // deterministically from raw; a Literal pref replays raw-verbatim
            // ("yess") instead, permanently hijacking the double-key escape
            // (the bug that made "yes" untypeable once this fired). Explicit
            // Ctrl+Shift+Z toggles (branch above) remain the only writer of
            // Literal prefs.
        } else {
            let result = compose_closed(word_raw, opts);
            let is_direct = !result.temp_english
                && !result.demoted
                && !result.applied_marks.iter().any(|m| m.non_adjacent)
                && SyllableStructure::parse(&result.text).is_valid()
                && !is_attested_overlay(&result.text, opts.user_attested.as_deref());
            if is_direct {
                store.record_direct_typed(&result.text);
            }
        }

        let snapshot = store.snapshot_for_method(&self.method);
        let save_file = store.is_dirty().then(|| store.snapshot_for_save());
        let save_tx = handle.save_tx.clone();
        drop(store);

        if let Some(file) = save_file {
            // Off-thread save (red-team C3): this only ENQUEUES the
            // snapshot — the actual disk write happens in
            // `buttre-platform/src/main.rs`'s event loop, never here (this
            // runs on the hook-callback thread). A full/disconnected
            // receiver is not an error worth surfacing on this hot path;
            // the next dirty commit will retry.
            let _ = save_tx.send(file);
        }

        self.apply_learning_snapshot(snapshot);
    }

    /// Override the backspace deletion mode (event-sourcing-completion Phase
    /// 4). `Keyboard::new` always starts at `BackspaceMode::Grapheme`; the
    /// platform layer calls this after loading `Settings` (and again after
    /// every method switch, since a new `Keyboard` instance restarts at the
    /// default) — see `buttre-platform/src/main.rs`.
    pub fn set_backspace_mode(&mut self, mode: BackspaceMode) {
        self.backspace_mode = mode;
    }

    /// Drain pending toggle learning signals (event-sourcing-completion
    /// Phase 5 seam — see `ToggleSignal`). Not implemented here; Phase 5's
    /// collector will poll this after each hook cycle.
    pub fn drain_toggle_signals(&mut self) -> Vec<ToggleSignal> {
        std::mem::take(&mut self.toggle_signals)
    }

    /// Learning collection for a composition-mode word committed OUT OF
    /// BAND — break keys, shortcuts, focus flush — where the host commits
    /// via `boundary_repair` + `reset` instead of a separator-driven
    /// `ConfirmComposition`. Must be called BEFORE the reset: it collects
    /// on the raw the executor still holds; after `reset` there is nothing
    /// left to learn from.
    ///
    /// No-op in multiword mode (its own `scroll_out_overflow` collects, and
    /// this raw would be the whole multi-word window, not one word) and for
    /// Nôm (see the `ConfirmComposition` arm: candidate selection, not the
    /// typed syllable, is what the user accepted).
    pub fn collect_pending_learning(&mut self) {
        if self.multiword || self.method == "nom" {
            return;
        }
        let raw = self.executor.raw_char_vec();
        if raw.is_empty() {
            return;
        }
        self.collect_and_refresh_learning(&raw);
    }

    /// Process a keystroke
    ///
    /// Returns a vector of actions to perform. Usually contains 1-2 actions:
    /// - Main action (DoNothing/Commit/Replace/UpdateComposition)
    /// - Optional ShowCandidates/HideCandidates for Nôm input
    pub fn process(&mut self, key: char) -> anyhow::Result<Vec<Action>> {
        self.next_word = None;
        if self.multiword {
            return self.process_multiword(key);
        }
        self.process_legacy(key)
    }

    /// The host committed candidate `value` (a Nôm character or compound —
    /// or, while suggestions are showing, the remainder picked from them):
    /// end the composition and return the next-word suggestions for what is
    /// now on screen, empty when the dictionary has none.
    ///
    /// Picking a suggestion chains: the lookup prefix becomes everything
    /// committed since the first candidate (`越` then `南` → suggestions for
    /// `越南`). While the returned list is non-empty [`Self::suggesting`] is
    /// true; the host shows it with an EMPTY preedit and routes only
    /// selection, navigation and Escape to it — every other key goes through
    /// [`Self::process`]/[`Self::backspace`] as usual, which end it.
    pub fn accept_candidate(&mut self, value: &str) -> Vec<buttre_engine::pipeline::Candidate> {
        let prefix = match self.next_word.take() {
            Some(mut prefix) => {
                prefix.push_str(value);
                prefix
            }
            None => value.to_string(),
        };
        self.reset();
        let suggestions = self.executor.continuations(&prefix);
        if !suggestions.is_empty() {
            self.next_word = Some(prefix);
        }
        suggestions
    }

    /// Is the last [`Self::accept_candidate`] list still showing (no key,
    /// backspace or reset since)?
    pub fn suggesting(&self) -> bool {
        self.next_word.is_some()
    }

    /// Multi-word rolling-window processing: append the key to the live window,
    /// scroll the oldest word out (to the frozen prefix) if over the cap,
    /// recompute the whole window, and emit the screen diff.  This keeps the
    /// last few words editable (re-tone after a typo) without desync, because
    /// the engine's tracked text always mirrors the on-screen recent text.
    fn process_multiword(&mut self, key: char) -> anyhow::Result<Vec<Action>> {
        let old = self.buffer.clone();
        self.raw.push(key);
        self.scroll_out_overflow();

        let raw = self.raw.clone();
        self.expand_macros(&raw);
        let window = self.compose_window(&raw);
        let new = format!("{}{}", self.committed, window);
        self.buffer = new.clone();

        Ok(vec![diff_to_action(&old, &new)])
    }

    fn process_legacy(&mut self, key: char) -> anyhow::Result<Vec<Action>> {
        // Process through engine pipeline
        let engine_actions = self.executor.process(key);

        // Frozen-literal composition (`toggle-composition-tsf`): the executor
        // still consumed the key — its raw buffer must stay authoritative so
        // un-freezing recomposes the WHOLE word — but the display is
        // overridden to the literal keystrokes for the rest of this word.
        if self.composition_literal {
            if let Some(actions) = self.render_literal_composition(&engine_actions) {
                return Ok(actions);
            }
        }

        // Convert engine actions to our actions
        let mut result = Vec::new();

        for action in &engine_actions {
            match action {
                EngineAction::DoNothing => {
                    // Character was buffered
                    self.buffer.push(key);
                    result.push(Action::DoNothing);
                }
                EngineAction::Commit(text) => {
                    // Append committed text to buffer
                    self.buffer.push_str(text);
                    result.push(Action::Commit(text.clone()));
                }
                EngineAction::Replace {
                    backspace_count,
                    text,
                } => {
                    // Update buffer
                    for _ in 0..*backspace_count {
                        self.buffer.pop();
                    }
                    self.buffer.push_str(text);

                    result.push(Action::Replace {
                        backspace_count: *backspace_count,
                        text: text.clone(),
                    });
                }
                EngineAction::UpdateComposition { text, cursor } => {
                    // Update buffer with current composition
                    self.buffer = text.clone();
                    result.push(Action::UpdateComposition {
                        text: text.clone(),
                        cursor: *cursor,
                    });
                }
                EngineAction::ConfirmComposition(text) => {
                    // Composition-mode shorthand seam: the separator that
                    // produced this action closed the word's raw run — the
                    // one moment expansion may fire (mirrors multiword's
                    // closed-run-only rule). No store wired → `apply_macro`
                    // returns `text` untouched and the take is a free move.
                    let raw = self.executor.take_confirmed_raw();
                    let confirmed = self.apply_macro(&raw, text.clone());
                    self.buffer = confirmed.clone();
                    // Learning collection, composition-mode half: this is
                    // the once-per-committed-word moment (the multiword
                    // counterpart is `scroll_out_overflow`) — the user just
                    // accepted this word by typing its separator. Nôm is
                    // excluded: its words commit through candidate
                    // selection, not through the syllable the user typed,
                    // so a direct-typed signal here would attest the
                    // PREEDIT quốc ngữ the user never accepted as-is. A
                    // shorthand expansion is excluded the same way: what
                    // landed is the EXPANSION, so attesting the trigger
                    // ("ko" when the user accepted "không") would teach a
                    // word they never accepted as itself.
                    if self.method != "nom" && confirmed == *text {
                        self.collect_and_refresh_learning(&raw);
                    }
                    result.push(Action::ConfirmComposition(confirmed));
                }
                EngineAction::ShowCandidates { candidates, input } => {
                    result.push(Action::ShowCandidates {
                        candidates: candidates.clone(),
                        input: input.clone(),
                    });
                }
                EngineAction::HideCandidates => {
                    result.push(Action::HideCandidates);
                }
            }
        }

        if result.is_empty() {
            result.push(Action::DoNothing);
        }

        // ALWAYS synchronize buffer with engine's canonical state
        // This prevents "ignored" characters in PermutationStage from lingering in buffer
        self.buffer = self.executor.get_buffer().to_string();

        Ok(result)
    }

    /// Process backspace — delete the last displayed grapheme while KEEPING the
    /// current word's composition alive, so the user can keep editing it (e.g.
    /// re-apply a tone after fixing a fast-typing error).
    ///
    /// ## Why not just reset
    ///
    /// The engine is recompute-from-raw.  A naive "pop one raw key" is wrong
    /// because raw order ≠ display order (the tone key is often typed last:
    /// `vieetj` → `việt`, so popping `j` removes the tone, not the `t`).  And a
    /// hard reset loses the composition, so tones can no longer be applied to the
    /// edited word.
    ///
    /// Instead we search for the raw-key subset that recomputes to *the current
    /// display minus its last grapheme*, then replay it.  Because the target is
    /// always a prefix of the old display, the emitted action is a clean
    /// `Replace { backspace_count: 1 }` (delete one visible char), while the
    /// engine's `char_buffer`/`last_output` stay in sync with the screen — so no
    /// desync (the bug the old reset-on-backspace was guarding against) and the
    /// word remains editable.
    ///
    /// Scope: this edits the CURRENT word (everything since the last separator
    /// reset the engine).  Backspacing past the word start returns `DoNothing`
    /// and lets the host delete the separator / previous word.
    pub fn backspace(&mut self) -> anyhow::Result<Action> {
        self.next_word = None;
        if self.multiword {
            return match self.backspace_mode {
                BackspaceMode::Raw => self.backspace_multiword_raw(),
                BackspaceMode::Grapheme => self.backspace_multiword(),
            };
        }
        self.backspace_legacy()
    }

    /// Backspace over the multi-word window: delete the last displayed grapheme,
    /// keeping the window editable.  When the window empties, reset so further
    /// backspaces fall back to the host (the frozen prefix is not editable).
    fn backspace_multiword(&mut self) -> anyhow::Result<Action> {
        if self.raw.is_empty() {
            // Past the editable window — let the host delete the frozen text and
            // start fresh so the engine never desyncs with off-window content.
            self.reset();
            return Ok(Action::DoNothing);
        }
        let old = self.buffer.clone();
        let raw = self.raw.clone();
        let window = self.compose_window(&raw);

        let mut target_chars: Vec<char> = window.chars().collect();
        target_chars.pop();
        let target: String = target_chars.into_iter().collect();

        // Map invalidation (event-sourcing-completion Phase 4, red-team
        // M5/M3 CRITICAL): the search below (`find_window_backspace_raw`) can
        // remove a raw key from the MIDDLE of the window, or truncate to an
        // arbitrary prefix — either can renumber every offset after the edit,
        // so a stale `toggle_map` entry could silently attach to the WRONG
        // word once the array is renumbered. Clear before searching (so the
        // search's own `compose_window` probes never contaminate on a stale
        // boundary either). Conservative — this also drops toggle state for
        // OTHER, untouched words still in the window — but always correct;
        // the user just re-toggles. `backspace_multiword_raw` (below) is the
        // precise-invalidation counterpart for the pure-truncation case.
        // `macro_map` shares the exact same invalidation story — mirror it.
        self.toggle_map.clear();
        self.macro_map.clear();

        self.raw = self.find_window_backspace_raw(&raw, &target);
        let raw2 = self.raw.clone();
        let new_window = self.compose_window(&raw2);
        let new = format!("{}{}", self.committed, new_window);
        self.buffer = new.clone();

        Ok(diff_to_action(&old, &new))
    }

    /// Raw-space backspace (event-sourcing-completion Phase 4,
    /// `BackspaceMode::Raw`): pop the last RAW keystroke and recompute — the
    /// trivially-correct inverse for an event-sourced buffer, no search
    /// needed (unlike grapheme mode). May delete more or less than one
    /// visible grapheme (undoing a tone key removes only the accent, for
    /// example); that trade-off is the mode's whole purpose.
    fn backspace_multiword_raw(&mut self) -> anyhow::Result<Action> {
        if self.raw.is_empty() {
            self.reset();
            return Ok(Action::DoNothing);
        }
        let old = self.buffer.clone();
        self.raw.pop();

        // Map invalidation, precise case: a pure tail truncation never
        // renumbers surviving offsets (unlike grapheme mode's arbitrary
        // rewrite above), so only entries pointing past the new (shorter)
        // raw length are stale — drop exactly those, keep the rest.
        let len = self.raw.len();
        self.toggle_map.retain(|&end, _| end <= len);
        self.macro_map.retain(|&end, _| end <= len);

        let raw = self.raw.clone();
        let new_window = self.compose_window(&raw);
        let new = format!("{}{}", self.committed, new_window);
        self.buffer = new.clone();

        Ok(diff_to_action(&old, &new))
    }

    fn backspace_legacy(&mut self) -> anyhow::Result<Action> {
        let raw: Vec<char> = self
            .executor
            .context()
            .char_buffer
            .iter()
            .map(|ci| ci.to_output_char())
            .collect();
        let old_display = self.executor.get_buffer().to_string();

        if raw.is_empty() || old_display.is_empty() {
            // Nothing composing here — let the host handle the backspace.
            self.reset();
            return Ok(Action::DoNothing);
        }

        let new_raw = match self.backspace_mode {
            // Same inverse as `backspace_multiword_raw`: drop the last raw
            // keystroke and recompute, no search.
            BackspaceMode::Raw => raw[..raw.len() - 1].to_vec(),
            BackspaceMode::Grapheme => {
                // Target display = current display with its last grapheme removed.
                let mut target_chars: Vec<char> = old_display.chars().collect();
                target_chars.pop();
                let target: String = target_chars.into_iter().collect();
                self.find_backspace_raw(&raw, &target)
            }
        };

        // Replay the chosen raw keys so the engine state matches the new display.
        self.executor.reset();
        for &ch in &new_raw {
            self.executor.process(ch);
        }
        let new_display = self.executor.get_buffer().to_string();
        self.buffer = new_display.clone();

        Ok(diff_to_action(&old_display, &new_display))
    }

    /// Find the raw-key subset whose recomputed display equals `target`.
    ///
    /// Preference order keeps as much of the word editable as possible:
    /// 1. Remove a single raw key (keeps later tone/transform keys intact —
    ///    handles `vieetj`→`việt`: removing `t` keeps the `j` tone → `việ`).
    /// 2. Truncate to a trailing prefix (handles multi-key graphemes built at
    ///    the end, e.g. `vieej`→`việ`: drop `eej` → `vi`).
    /// 3. Fall back to dropping the last raw key (undo one keystroke).
    fn find_backspace_raw(&mut self, raw: &[char], target: &str) -> Vec<char> {
        for i in (0..raw.len()).rev() {
            let cand: Vec<char> = raw
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, c)| *c)
                .collect();
            if self.display_of(&cand) == target {
                return cand;
            }
        }
        for k in (0..raw.len()).rev() {
            if self.display_of(&raw[..k]) == target {
                return raw[..k].to_vec();
            }
        }
        raw[..raw.len() - 1].to_vec()
    }

    /// Recompute the display a given raw-key sequence would produce.
    /// Mutates the executor; callers replay the chosen sequence afterwards.
    fn display_of(&mut self, raw: &[char]) -> String {
        self.executor.reset();
        for &ch in raw {
            self.executor.process(ch);
        }
        self.executor.get_buffer().to_string()
    }

    /// Process backspace when candidates are showing (Nôm mode)
    ///
    /// This method properly syncs the executor state with the keyboard buffer
    /// after removing a character. It:
    /// 1. Pops one character from buffer
    /// 2. Resets the executor
    /// 3. Re-processes the remaining buffer through the executor
    /// 4. Returns the new candidates
    ///
    /// Returns: (remaining_buffer, candidates) or None if buffer is empty
    pub fn backspace_with_candidates(
        &mut self,
    ) -> Option<(String, Vec<buttre_engine::pipeline::Candidate>)> {
        if self.buffer.is_empty() {
            return None;
        }

        // Pop one character
        self.buffer.pop();

        // If buffer is now empty, reset and return empty
        if self.buffer.is_empty() {
            self.executor.reset();
            return Some((String::new(), vec![]));
        }

        // Reset executor to clear stale state
        self.executor.reset();

        // Re-process each character in the remaining buffer
        let buffer_copy = self.buffer.clone();

        // Process each character to rebuild executor state
        let mut last_candidates = vec![];
        for ch in buffer_copy.chars() {
            let actions = self.executor.process(ch);

            // Extract candidates from actions
            for action in actions {
                if let EngineAction::ShowCandidates { candidates, .. } = action {
                    last_candidates = candidates;
                }
            }
        }

        Some((self.buffer.clone(), last_candidates))
    }

    /// Reset state — hard reset (clears the whole window + frozen prefix).
    /// Called on word-boundary / cursor-relocation keys (Enter, arrows, mouse,
    /// modifiers) so the editable window never spans a cursor jump.
    pub fn reset(&mut self) {
        self.next_word = None;
        self.executor.reset();
        self.buffer.clear();
        self.raw.clear();
        self.committed.clear();
        // Map invalidation (event-sourcing-completion Phase 4): a hard reset
        // discards `raw` entirely, so every toggle offset is stale by
        // definition. `macro_map` shares the same invalidation story.
        self.toggle_map.clear();
        self.macro_map.clear();
        // Also drop any un-drained learning signals: a hard reset (Enter, mouse,
        // focus change) ends the editing session, so a pending signal whose word
        // never re-commits with a matching raw must not survive to be mis-matched
        // against an identical raw sequence typed later in a different context.
        self.toggle_signals.clear();
        // The composition this froze is gone with the reset.
        self.composition_literal = false;
    }

    /// Word-boundary final repair probe (event-sourcing-completion Phase 3):
    /// see `buttre_engine::pipeline::PipelineExecutor::boundary_repair`.
    ///
    /// Meaningful only for the single-word/legacy path (TSF, Nôm) — a TSF
    /// commit point (Enter, or a buffer-reset key) ends the composition
    /// directly, bypassing `process()`/`ConfirmComposition` entirely, so the
    /// platform layer calls this explicitly BEFORE ending the composition to
    /// fold the correction in. `multiword` mode already threads `closed` per
    /// word through `compose_one_word` on every window recompute (see its
    /// doc) — a separate retroactive query there would be redundant, so this
    /// always returns `None` when `multiword` is active.
    /// Shorthand note: this is the composition mode's SECOND commit surface
    /// (Enter/nav bypass `process()` entirely), so the same closed-run macro
    /// lookup applied at `ConfirmComposition` runs here too — a trigger
    /// committed via Enter must expand exactly like one committed via space.
    /// The expansion check cannot hide behind the repair's own `None`
    /// ("projection identical to display", e.g. raw `vn` composes to `vn`):
    /// identical-projection words are precisely where triggers usually live,
    /// so the store is consulted whenever macros are wired and the buffer is
    /// non-empty.
    pub fn boundary_repair(&self) -> Option<String> {
        if self.multiword {
            return None;
        }
        let repaired = self.executor.boundary_repair();
        if self.macros.is_some() {
            let raw = self.executor.raw_char_vec();
            if !raw.is_empty() {
                let display = repaired
                    .clone()
                    .unwrap_or_else(|| self.executor.syllable().to_string());
                let expanded = self.apply_macro(&raw, display.clone());
                if expanded != display {
                    return Some(expanded);
                }
            }
        }
        repaired
    }

    // ── Multi-word window helpers ─────────────────────────────────────────────

    /// A window separator at `raw[i]`: anything that is not an alphanumeric
    /// key. Telex tone keys (s/f/r/x/j/w/z) and VNI digits are alphanumeric →
    /// part of a word; spaces and punctuation split words and are emitted
    /// literally — except a symbol trigger (`i^` → î) typed right after a
    /// word character, which belongs to that word.
    fn is_window_separator(&self, raw: &[char], i: usize) -> bool {
        let c = raw[i];
        if c.is_alphanumeric() {
            return false;
        }
        !(self.symbol_triggers.contains(&c) && i > 0 && !self.is_window_separator(raw, i - 1))
    }

    /// Count word runs (maximal non-separator runs) in `raw`.
    fn window_word_count(&self, raw: &[char]) -> usize {
        let mut count = 0;
        let mut in_word = false;
        for i in 0..raw.len() {
            if self.is_window_separator(raw, i) {
                in_word = false;
            } else if !in_word {
                count += 1;
                in_word = true;
            }
        }
        count
    }

    /// Scroll the oldest word(s) out of the live window into the frozen prefix
    /// when over the word/char cap.
    fn scroll_out_overflow(&mut self) {
        while self.window_word_count(&self.raw) > MAX_WINDOW_WORDS
            || self.raw.len() > MAX_WINDOW_RAW
        {
            let n = self.raw.len();
            let mut i = 0;
            while i < n && self.is_window_separator(&self.raw, i) {
                i += 1;
            }
            let word_start = i;
            while i < n && !self.is_window_separator(&self.raw, i) {
                i += 1;
            }
            let word_end = i;
            while i < n && self.is_window_separator(&self.raw, i) {
                i += 1;
            }
            if i == 0 {
                break; // nothing to drop
            }
            let head: Vec<char> = self.raw[..i].to_vec();
            let frozen = self.compose_window(&head);
            self.committed.push_str(&frozen);

            // Personal-learning word-commit signal collection (event-
            // sourcing-completion Phase 5) — ONLY for a word truly CLOSED by
            // a real separator (`i > word_end`, i.e. at least one trailing
            // separator char followed it within `head`), matching the exact
            // closed/open distinction `compose_window` already used to
            // render `frozen` above (see its doc): the pathological "no
            // separator anywhere, forced out by the raw-length safety cap"
            // case is left uncollected, same as it is left un-repaired.
            // Must run BEFORE `self.raw.drain` below — `word_start`/
            // `word_end` index into the CURRENT `self.raw`.
            if i > word_end {
                let word_raw: Vec<char> = self.raw[word_start..word_end].to_vec();
                self.collect_and_refresh_learning(&word_raw);
            }

            self.raw.drain(..i);

            // Map re-anchor (event-sourcing-completion Phase 4, red-team
            // M5/M3): entries fully inside the scrolled-out prefix (`end <=
            // i`) are now permanently baked into `committed` above (rendered
            // with the CURRENT map, before this drain) — drop them. Entries
            // for the surviving window shift left by `i` so they keep
            // pointing at the same word. Precise, not a wholesale clear:
            // scrolling is routine (happens on nearly every keystroke once
            // the window is full), so clearing here would make toggles
            // evaporate on ordinary continued typing, not just on edits.
            // NOTE: `filter` then `map` (not `filter_map(.., .then_some(...))`
            // or `.then(...)`) — `end - i` must only ever be evaluated for
            // entries that already passed the `end > i` guard, or it
            // underflows for any entry with `end <= i`.
            self.toggle_map = self
                .toggle_map
                .iter()
                .filter(|&(&end, _)| end > i)
                .map(|(&end, &literal)| (end - i, literal))
                .collect();
            // `macro_map` shares the exact same re-anchor story as
            // `toggle_map` above — a scrolled-out expansion is already baked
            // into `committed` (via `frozen` = `compose_window(&head)`,
            // computed before this drain), surviving entries shift left.
            self.macro_map = self
                .macro_map
                .iter()
                .filter(|&(&end, _)| end > i)
                .map(|(&end, expansion)| (end - i, expansion.clone()))
                .collect();
        }
    }

    /// Word-run boundaries in `raw`: `(start, end)` for each maximal
    /// alphanumeric span, split at natural separators AND at any forced
    /// toggle boundary (event-sourcing-completion Phase 4 — a toggle closes
    /// a word even without a typed separator, so later raw chars start a new
    /// run instead of extending the toggled one). Pure query; separators
    /// themselves are not returned, callers emit them verbatim.
    fn word_runs(&self, raw: &[char]) -> Vec<(usize, usize)> {
        let mut runs = Vec::new();
        let mut i = 0;
        while i < raw.len() {
            if self.is_window_separator(raw, i) {
                i += 1;
                continue;
            }
            let start = i;
            let mut end = start;
            while end < raw.len() && !self.is_window_separator(raw, end) {
                end += 1;
            }
            if let Some(&forced) = self
                .toggle_map
                .keys()
                .filter(|&&b| b > start && b <= end)
                .min()
            {
                end = forced;
            }
            runs.push((start, end));
            i = end;
        }
        runs
    }

    /// The `(start, end)` bounds of the last word run in `raw` (see
    /// `word_runs`), or `None` if the window holds no word to act on (empty,
    /// or trailing separators only).
    fn last_word_run(&self, raw: &[char]) -> Option<(usize, usize)> {
        self.word_runs(raw).last().copied()
    }

    /// Compose a window's raw keys: compose each alphanumeric word run via the
    /// engine, emit separators literally, and concatenate.
    ///
    /// A word run is `closed` (word-boundary final repair,
    /// event-sourcing-completion Phase 3) iff a separator follows it within
    /// `raw` — the moment of complete evidence. The trailing word with no
    /// separator yet (`i == raw.len()`) is still open/editable, so it keeps
    /// the per-keystroke live-typing projection. Re-opening a closed word
    /// (backspacing its separator away) is automatic and needs no special
    /// casing: the very next call here simply finds `closed = false` for it.
    ///
    /// A run whose end is in `toggle_map` (event-sourcing-completion Phase 4)
    /// overrides this: `Some(true)` renders literal(raw) case-preserved (no
    /// compose at all); `Some(false)` renders compose(raw) with `closed =
    /// true` — the toggle itself closed the word, regardless of whether a
    /// real separator ever follows.
    ///
    /// Precedence: **toggle > macro > compose**. A run's `macro_map` entry
    /// (shorthand/gõ tắt expansion, populated by `expand_macros`) is checked
    /// only when no toggle entry exists, so `Ctrl+Shift+Z` on a just-expanded
    /// word reverts it to literal raw with zero special-casing in
    /// `toggle_last_word` — the toggle entry it writes simply wins here.
    fn compose_window(&mut self, raw: &[char]) -> String {
        self.compose_window_inner(raw, false)
    }

    fn compose_window_inner(&mut self, raw: &[char], close_trailing: bool) -> String {
        let runs = self.word_runs(raw);
        let mut out = String::new();
        let mut cursor = 0;
        for (start, end) in runs {
            // Separators (or nothing) between the previous run and this one.
            out.push_str(&raw[cursor..start].iter().collect::<String>());
            let word = &raw[start..end];
            let rendered = match self.toggle_map.get(&end).copied() {
                Some(true) => word.iter().collect::<String>(),
                // Toggle → composed OVERRIDES any stored raw-pref (Combined
                // Contract: toggle > pref). Route through the prefs-suppressed
                // forced projection, not the pref-consulting `compose_one_word`,
                // so a stored `Pref::Literal` can't make this direction
                // unreachable.
                Some(false) => self.executor.compose_word_forced_composed(word, true),
                None => match self.macro_map.get(&end) {
                    Some(expansion) => expansion.clone(),
                    None => self.compose_one_word(word, close_trailing || end < raw.len()),
                },
            };
            out.push_str(&rendered);
            cursor = end;
        }
        out.push_str(&raw[cursor..].iter().collect::<String>());
        out
    }

    /// Scan the CURRENT window for closed word runs (`end < raw.len()`,
    /// i.e. a real separator already follows) whose raw exactly matches an
    /// enabled shorthand/gõ tắt trigger, populating `macro_map` for any run
    /// not already resolved. Collision safety (see `crate::state::macros`'s
    /// module doc): the still-open trailing word is never checked, so a
    /// macro never fires until its full raw run is unambiguously closed.
    ///
    /// A run already in `toggle_map` is skipped — `compose_window`'s
    /// precedence would ignore a macro entry there anyway (toggle wins), so
    /// inserting one would be dead state. A run already in `macro_map` is
    /// skipped too (idempotent — this runs on every keystroke while the
    /// window still contains the closed run).
    ///
    /// No-op when shorthand is unwired (`self.macros == None`) —
    /// byte-identical to `Settings::shorthand == false`.
    ///
    /// Known obscure interaction: a `Ctrl+Shift+Z` toggle FORCES a run
    /// boundary at the toggled word's end (see `toggle_last_word`'s doc), so
    /// a trigger typed immediately after — e.g. freeze "x", then type
    /// "vn " — sees "vn" as its own closed run and CAN expand, even though
    /// no real separator was typed between them. This matches the
    /// documented "toggle closes the word, continued typing starts a new
    /// one" model exactly; it is not a bug, just worth knowing if a macro
    /// ever seems to fire "without a space".
    fn expand_macros(&mut self, raw: &[char]) {
        self.expand_macros_inner(raw, false);
    }

    fn expand_macros_inner(&mut self, raw: &[char], close_trailing: bool) {
        let Some(handle) = self.macros.clone() else {
            return;
        };
        let mut hits = Vec::new();
        for (start, end) in self.word_runs(raw) {
            if !close_trailing && end >= raw.len() {
                continue; // still open — the user may still be typing it
            }
            if self.toggle_map.contains_key(&end) || self.macro_map.contains_key(&end) {
                continue;
            }
            let word_str: String = raw[start..end].iter().collect();
            let store = handle.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(expansion) = store.lookup(&word_str) {
                hits.push((end, expansion.to_string()));
            }
        }
        for (end, expansion) in hits {
            self.macro_map.insert(end, expansion);
        }
    }

    /// Close the live multiword window at an out-of-band line terminator
    /// (`Enter` in commit-as-you-go / no-preedit mode), returning the in-place
    /// screen diff (`Action::Replace` / `Action::DoNothing`) without appending
    /// the terminator itself, collecting personal learning for the window's
    /// word runs, and resetting the rolling window so later deletions never
    /// cross the line/submission boundary.
    pub fn finish_multiword_line(&mut self) -> Action {
        if !self.multiword || self.raw.is_empty() {
            self.reset();
            return Action::DoNothing;
        }
        let old = self.buffer.clone();
        let raw = self.raw.clone();
        self.expand_macros_inner(&raw, true);
        let window = self.compose_window_inner(&raw, true);
        let new = format!("{}{}", self.committed, window);
        let action = diff_to_action(&old, &new);
        for (start, end) in self.word_runs(&raw) {
            let word_raw: Vec<char> = raw[start..end].to_vec();
            self.collect_and_refresh_learning(&word_raw);
        }
        self.reset();
        action
    }

    /// Composition-mode counterpart of the multiword `macro_map` consult:
    /// given a CLOSED word run's raw keys and its composed rendering, return
    /// the expansion when the raw exactly matches an enabled trigger, else
    /// the composed text unchanged. Pure projection over the raw log — no
    /// state is written, so re-deriving (backspace re-opens the word, next
    /// confirm re-checks) is automatic. Callers guarantee closedness: the
    /// two call sites are `ConfirmComposition` (separator just closed the
    /// run) and `boundary_repair` (Enter/nav commit closes it).
    fn apply_macro(&self, raw: &[char], composed: String) -> String {
        let Some(handle) = self.macros.clone() else {
            return composed;
        };
        if raw.is_empty() {
            return composed;
        }
        let key: String = raw.iter().collect();
        let store = handle.lock().unwrap_or_else(PoisonError::into_inner);
        match store.lookup(&key) {
            Some(expansion) => expansion.to_string(),
            None => composed,
        }
    }

    /// Toggle the last (current) window word between `literal(raw)` and
    /// `compose(raw)` (event-sourcing-completion Phase 4) — the raw-log
    /// architecture's own bidirectional escape hatch, repeatable in either
    /// direction (unlike Unikey's one-shot Ctrl+Shift+Esc, which destroys the
    /// composed form and can't be pressed again to undo itself).
    ///
    /// Also FREEZES the word: from this point it is treated as closed
    /// regardless of whether a real separator ever follows, so continued
    /// typing starts a NEW word instead of extending the toggled one. This
    /// prevents a tone/transform key typed right after the toggle from
    /// silently mutating the frozen word (the junk-letter cascade) and from
    /// mis-attributing a later learning signal to the wrong raw span.
    ///
    /// No-op (`None`) when: not in multiword mode (composition backends have
    /// [`Self::toggle_composition`] instead; Nôm/native scripts have no
    /// literal/composed duality to flip), or the window holds no word to
    /// toggle (empty, or only trailing separators).
    pub fn toggle_last_word(&mut self) -> Option<Action> {
        if !self.multiword {
            return None;
        }
        let raw = self.raw.clone();
        let (start, end) = self.last_word_run(&raw)?;
        if start >= end {
            return None;
        }

        let old = self.buffer.clone();
        // First toggle (no entry, or a prior `false`/compose entry) goes
        // literal; toggling an existing literal entry flips it back.
        let now_literal = !matches!(self.toggle_map.get(&end), Some(true));
        self.toggle_map.insert(end, now_literal);

        let raw_sequence: String = raw[start..end].iter().collect();
        self.toggle_signals.push(ToggleSignal {
            raw_sequence,
            literal: now_literal,
        });

        let window = self.compose_window(&raw);
        let new = format!("{}{}", self.committed, window);
        self.buffer = new.clone();

        Some(diff_to_action(&old, &new))
    }

    /// Flip the OPEN composition between its literal keystrokes and the
    /// composed Vietnamese projection — the composition-backend counterpart of
    /// [`Self::toggle_last_word`] (`toggle-composition-tsf`).
    ///
    /// Bidirectional and repeatable: `dads` → `đá` → hotkey → `dads` → hotkey
    /// → `đá`. Like the multiword toggle it also FREEZES the word — while
    /// literal, the rest of this word renders verbatim, including the text
    /// that finally commits at the separator — so a tone key typed after the
    /// toggle cannot silently re-diacritic the word the user just rejected.
    /// The freeze ends with the word (see [`Self::composition_literal`]).
    ///
    /// Scope: the OPEN composition only. A word already committed to the
    /// application is out of reach — recovering it would mean reading text
    /// back out of the host document, which this layer has no access to.
    ///
    /// # Returns
    ///
    /// The composition update to apply, or `None` when there is nothing to
    /// toggle: multiword mode (use [`Self::toggle_last_word`]) or an empty
    /// composition.
    pub fn toggle_composition(&mut self) -> Option<Action> {
        if self.multiword {
            return None;
        }
        let raw = self.executor.raw_char_vec();
        if raw.is_empty() {
            return None;
        }

        self.composition_literal = !self.composition_literal;
        let text = if self.composition_literal {
            self.executor.raw_display_string()
        } else {
            // Recompose from the raw the executor still holds. `closed=false`:
            // the word is open by definition here, so it keeps the live
            // projection exactly as continued typing would.
            self.executor.compose_word_forced_composed(&raw, false)
        };

        self.toggle_signals.push(ToggleSignal {
            raw_sequence: self.executor.raw_display_string(),
            literal: self.composition_literal,
        });

        self.buffer = text.clone();
        let cursor = text.chars().count();
        Some(Action::UpdateComposition { text, cursor })
    }

    /// Render one keystroke's worth of output while the composition is frozen
    /// literal (see [`Self::composition_literal`]).
    ///
    /// `None` means "not handled — fall through to the normal conversion":
    /// either the word already ended without a `ConfirmComposition` (a
    /// separator typed on an empty composition), or there is no raw left to
    /// render. Both also un-freeze, so the next word starts composed.
    fn render_literal_composition(
        &mut self,
        engine_actions: &[EngineAction],
    ) -> Option<Vec<Action>> {
        let confirmed = engine_actions
            .iter()
            .enumerate()
            .find_map(|(i, a)| match a {
                EngineAction::ConfirmComposition(_) => Some(i),
                _ => None,
            });

        if let Some(confirm_idx) = confirmed {
            // The separator closed the word: commit the LITERAL keystrokes,
            // not the composed form the executor produced. Shorthand is
            // deliberately skipped — a toggled word is an explicit rejection
            // of any automatic rewriting, matching multiword's `toggle > macro`
            // precedence. The raw stash is drained so it cannot leak into the
            // next word's expansion check.
            let _ = self.executor.take_confirmed_raw();
            let literal = self.executor.take_confirmed_display();
            self.composition_literal = false;

            let mut out = Vec::with_capacity(engine_actions.len());
            for (i, action) in engine_actions.iter().enumerate() {
                if i == confirm_idx {
                    out.push(Action::ConfirmComposition(literal.clone()));
                } else {
                    out.push(convert_engine_action(action));
                }
            }
            // Mirror the normal path's ending state: the executor reset at the
            // separator, so the tracked display is whatever it now holds.
            self.buffer = self.executor.get_buffer().to_string();
            return Some(out);
        }

        let text = self.executor.raw_display_string();
        if text.is_empty() {
            self.composition_literal = false;
            return None;
        }
        self.buffer = text.clone();
        let cursor = text.chars().count();
        Some(vec![Action::UpdateComposition { text, cursor }])
    }

    /// Compose a single separator-free word via the executor (recompute-from-raw).
    ///
    /// `closed`: `true` when this word has a separator after it in the caller's
    /// window (see `compose_window`) — after the normal per-keystroke
    /// recompute, probe the word-boundary CLOSED projection
    /// (`PipelineExecutor::boundary_repair`) and adopt it when it differs
    /// (event-sourcing-completion Phase 3). `false` leaves the live per-
    /// keystroke (open) projection untouched — this is the still-editable
    /// trailing word.
    fn compose_one_word(&mut self, word: &[char], closed: bool) -> String {
        self.executor.reset();
        for &c in word {
            self.executor.process(c);
        }
        if closed {
            if let Some(repaired) = self.executor.boundary_repair() {
                return repaired;
            }
        }
        self.executor.get_buffer().to_string()
    }

    /// Find the window raw-key subset that recomputes to `target` (the window
    /// display minus its last grapheme).  Same strategy as the single-word
    /// backspace: prefer single-key removal (keeps later tones), then a trailing
    /// prefix, then drop the last key.
    fn find_window_backspace_raw(&mut self, raw: &[char], target: &str) -> Vec<char> {
        for idx in (0..raw.len()).rev() {
            let cand: Vec<char> = raw
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != idx)
                .map(|(_, c)| *c)
                .collect();
            if self.compose_window(&cand) == target {
                return cand;
            }
        }
        for k in (0..raw.len()).rev() {
            if self.compose_window(&raw[..k]) == target {
                return raw[..k].to_vec();
            }
        }
        raw[..raw.len() - 1].to_vec()
    }

    /// Get current buffer
    pub fn buffer(&self) -> &str {
        &self.buffer
    }
}

/// Collect the `"A-x"` / `"A-S-x"` rules (`Config::to_pipeline_config`'s
/// naming) into the AltGr lookup table.
fn altgr_layers(config: &PipelineConfig) -> HashMap<(char, bool), String> {
    config
        .transform_rules
        .iter()
        .filter_map(|(rule, text)| {
            let (shift, key) = match rule.strip_prefix("A-S-") {
                Some(key) => (true, key),
                None => (false, rule.strip_prefix("A-")?),
            };
            let mut chars = key.chars();
            let key = chars.next()?;
            chars.next().is_none().then(|| ((key, shift), text.clone()))
        })
        .collect()
}

/// Translate an engine action into the public one, verbatim and with NO
/// buffer bookkeeping.
///
/// `process_legacy`'s main loop does its own bookkeeping per arm and so cannot
/// use this; `render_literal_composition` needs the plain translation for the
/// actions it passes through untouched (the separator's `Commit`, candidate UI
/// events) while substituting only the `ConfirmComposition` payload.
fn convert_engine_action(action: &EngineAction) -> Action {
    match action {
        EngineAction::DoNothing => Action::DoNothing,
        EngineAction::Commit(text) => Action::Commit(text.clone()),
        EngineAction::Replace {
            backspace_count,
            text,
        } => Action::Replace {
            backspace_count: *backspace_count,
            text: text.clone(),
        },
        EngineAction::UpdateComposition { text, cursor } => Action::UpdateComposition {
            text: text.clone(),
            cursor: *cursor,
        },
        EngineAction::ConfirmComposition(text) => Action::ConfirmComposition(text.clone()),
        EngineAction::ShowCandidates { candidates, input } => Action::ShowCandidates {
            candidates: candidates.clone(),
            input: input.clone(),
        },
        EngineAction::HideCandidates => Action::HideCandidates,
    }
}

/// Build the screen action to go from `old` display text to `new` via a
/// common-prefix diff (mirrors the output stage): backspace the differing tail
/// of `old`, then emit the differing tail of `new`.
fn diff_to_action(old: &str, new: &str) -> Action {
    let old_c: Vec<char> = old.chars().collect();
    let new_c: Vec<char> = new.chars().collect();
    let mut p = 0;
    while p < old_c.len() && p < new_c.len() && old_c[p] == new_c[p] {
        p += 1;
    }
    let backspace_count = old_c.len() - p;
    let text: String = new_c[p..].iter().collect();
    if backspace_count == 0 && text.is_empty() {
        Action::DoNothing
    } else if backspace_count == 0 {
        Action::Commit(text)
    } else {
        Action::Replace {
            backspace_count,
            text,
        }
    }
}
