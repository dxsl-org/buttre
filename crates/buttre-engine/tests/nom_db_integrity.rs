//! Integrity of the shipped `buttre_nom.db`: every candidate is committed verbatim,
//! so an invisible character in `char` ends up in the user's document.

use rusqlite::Connection;
use std::collections::HashSet;
use std::path::PathBuf;

fn open_db() -> Connection {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../buttre_nom.db");
    Connection::open(&path).unwrap_or_else(|e| panic!("open {}: {e}", path.display()))
}

/// Control, format (BOM, ZWSP, bidi), private-use and space characters never belong
/// in a Nôm candidate. Variation selectors (IVS, U+E0100..) are combining marks and allowed.
fn is_invisible(c: char) -> bool {
    c.is_control()
        || c.is_whitespace()
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{FEFF}')
        || matches!(c, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{10FFFF}')
}

#[test]
fn nom_candidates_have_no_invisible_characters() {
    let db = open_db();
    let mut stmt = db.prepare("SELECT id, char FROM nom_data").unwrap();
    let bad: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .filter(|(_, s): &(i64, String)| s.chars().any(is_invisible))
        .collect();
    assert!(
        bad.is_empty(),
        "invisible characters in candidates: {bad:?}"
    );
}

#[test]
fn nom_candidates_are_unique() {
    let db = open_db();
    let mut stmt = db.prepare("SELECT char FROM nom_data").unwrap();
    let mut seen = HashSet::new();
    let dupes: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .filter(|s| !seen.insert(s.clone()))
        .collect();
    assert!(dupes.is_empty(), "duplicate candidates: {dupes:?}");
}

#[test]
fn cua_ranks_its_single_character_first() {
    assert_eq!(top_for(&open_db(), "của"), "𧵑");
}

fn top_for(db: &Connection, query: &str) -> String {
    db.query_row(
        "SELECT nom_data.char FROM nom_fts JOIN nom_data ON nom_fts.rowid = nom_data.id \
         WHERE nom_fts.keywords MATCH ?1 ORDER BY nom_data.freq DESC LIMIT 1",
        [query],
        |r| r.get(0),
    )
    .unwrap()
}

/// Nôm Na Việt compounds are searchable with their toneless syllables run
/// together, and the exact two-syllable compound outranks longer phrases.
#[test]
fn toneless_phrase_finds_compound() {
    let db = open_db();
    assert_eq!(top_for(&db, "vietnam*"), "越南");
    assert_eq!(top_for(&db, "quocngu*"), "國語");
    assert_eq!(top_for(&db, "việt* AND nam*"), "越南");
}
