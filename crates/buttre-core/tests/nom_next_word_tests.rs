//! Nôm next-word suggestions at the `Keyboard` level: after a candidate is
//! committed (`accept_candidate`), the dictionary's compounds that continue
//! it are offered, and any key the keyboard processes ends the offer.

use buttre_core::{Action, Keyboard, KeyboardBuilder};
use buttre_engine::pipeline::Candidate;
use std::path::PathBuf;

fn nom() -> Keyboard {
    let db = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../buttre_nom.db");
    assert!(db.exists(), "buttre_nom.db ships at the workspace root");
    KeyboardBuilder::nom_with_composition(Some(db), true).expect("nom keyboard")
}

/// Type `keys` and return the last candidate list the keyboard offered.
fn lookup(kb: &mut Keyboard, keys: &str) -> Vec<Candidate> {
    let mut last = Vec::new();
    for ch in keys.chars() {
        for action in kb.process(ch).unwrap() {
            if let Action::ShowCandidates { candidates, .. } = action {
                last = candidates;
            }
        }
    }
    last
}

fn values(candidates: &[Candidate]) -> Vec<&str> {
    candidates.iter().map(Candidate::get_value).collect()
}

/// Type `việt`, commit 越 from its lookup.
fn commit_viet(kb: &mut Keyboard) -> Vec<Candidate> {
    let candidates = lookup(kb, "vieetj");
    assert!(
        values(&candidates).contains(&"越"),
        "越 is offered for việt"
    );
    kb.accept_candidate("越")
}

#[test]
fn committing_viet_suggests_nam_with_its_reading() {
    let mut kb = nom();
    let suggestions = commit_viet(&mut kb);
    let nam = suggestions
        .iter()
        .find(|c| c.get_value() == "南")
        .expect("越南 continues 越");
    assert_eq!(nam.text, "南 (nam)");
    assert!(kb.suggesting());
    assert_eq!(kb.buffer(), "", "the composition ended with the commit");
}

#[test]
fn picking_a_suggestion_chains_on_the_whole_compound() {
    let mut kb = nom();
    commit_viet(&mut kb);
    let next = kb.accept_candidate("南");
    assert!(!next.is_empty(), "越南… compounds continue 越南");
    assert!(kb.suggesting());
}

#[test]
fn a_letter_ends_suggestions_and_starts_a_new_syllable() {
    let mut kb = nom();
    commit_viet(&mut kb);
    let actions = kb.process('n').unwrap();
    assert!(!kb.suggesting());
    assert!(actions.contains(&Action::UpdateComposition {
        text: "n".into(),
        cursor: 1
    }));
    // Picking from that new lookup is a fresh compound, not 越 + it.
    let fresh = kb.accept_candidate("南");
    assert!(fresh.iter().all(|c| c.get_value() != "南"));
}

#[test]
fn backspace_and_reset_end_suggestions() {
    let mut kb = nom();
    commit_viet(&mut kb);
    kb.backspace().unwrap();
    assert!(!kb.suggesting());

    commit_viet(&mut kb);
    kb.reset();
    assert!(!kb.suggesting());
}

#[test]
fn keyboards_without_a_dictionary_never_suggest() {
    let mut kb = KeyboardBuilder::telex_with_composition(true).unwrap();
    assert!(kb.accept_candidate("越").is_empty());
    assert!(!kb.suggesting());
}
