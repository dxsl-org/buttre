//! Integrity of the shipped `buttre_nom.db`: every candidate is committed verbatim,
//! so an invisible character, punctuation, or corrupted reading ends up in the user's document.

use rusqlite::Connection;
use std::collections::HashSet;
use std::path::PathBuf;
use unicode_normalization::UnicodeNormalization;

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

/// Every character in `nom_data.char` must be a valid Han/Nôm ideograph, radical,
/// Vietnamese alternate reading mark (U+16FF0/U+16FF1), or Ideographic Variation Selector.
fn is_valid_nom_char(c: char) -> bool {
    matches!(
        c as u32,
        0x4E00..=0x9FFF
            | 0x3400..=0x4DBF
            | 0x20000..=0x2A6DF
            | 0x2A700..=0x2B73F
            | 0x2B740..=0x2B81F
            | 0x2B820..=0x2CEAF
            | 0x2CEB0..=0x2EBEF
            | 0x2EBF0..=0x2EE5F
            | 0x30000..=0x3134F
            | 0x31350..=0x323AF
            | 0x323B0..=0x3347F
            | 0x2E80..=0x2EFF
            | 0x2F00..=0x2FDF
            | 0x3007
            | 0xFA0E
            | 0xFA0F
            | 0xFA11
            | 0xFA13
            | 0xFA14
            | 0xFA1F
            | 0xFA21
            | 0xFA23
            | 0xFA24
            | 0xFA27
            | 0xFA28
            | 0xFA29
            | 0x16FF0..=0x16FF1
            | 0xE0100..=0xE01EF
    )
}

#[test]
fn nom_db_and_fts_pass_sqlite_integrity_checks() {
    let db = open_db();
    let check: String = db
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(check, "ok");

    db.execute("INSERT INTO nom_fts(nom_fts) VALUES('integrity-check')", [])
        .expect("nom_fts integrity-check");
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
fn nom_candidates_contain_only_valid_nfc_nom_characters() {
    let db = open_db();
    let mut stmt = db.prepare("SELECT id, char FROM nom_data").unwrap();
    let mut bad = Vec::new();
    for row in stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .unwrap()
    {
        let (id, s) = row.unwrap();
        let is_nfc = s.nfc().eq(s.chars());
        let all_valid = !s.is_empty() && s.chars().all(is_valid_nom_char);
        if !is_nfc || !all_valid {
            bad.push((id, s));
            if bad.len() >= 10 {
                break;
            }
        }
    }
    assert!(bad.is_empty(), "invalid or non-NFC candidates: {bad:?}");
}

#[test]
fn nom_meanings_and_keywords_are_clean_nfc() {
    let db = open_db();
    let mut stmt = db
        .prepare("SELECT id, char, meaning, keywords FROM nom_data")
        .unwrap();
    let mut bad = Vec::new();
    for row in stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .unwrap()
    {
        let (id, ch, meaning, keywords) = row.unwrap();
        let meaning_nfc = meaning.nfc().eq(meaning.chars());
        let kw_nfc = keywords.nfc().eq(keywords.chars());
        let has_noise = meaning.chars().any(|c| {
            c.is_ascii_digit()
                || matches!(c, '※' | '；' | '⇔' | 'ⓗ' | 'ⓥ' | '！' | '？' | '。')
                || c as u32 > 0x1EF9
        });
        let kw_has_noise = keywords.chars().any(|c| {
            c.is_ascii_digit() || matches!(c, '※' | '；' | '⇔' | 'ⓗ' | 'ⓥ') || c as u32 > 0x1EF9
        });
        if meaning.trim().is_empty()
            || keywords.trim().is_empty()
            || !meaning_nfc
            || !kw_nfc
            || has_noise
            || kw_has_noise
        {
            bad.push((id, ch, meaning));
            if bad.len() >= 10 {
                break;
            }
        }
    }
    assert!(
        bad.is_empty(),
        "corrupted or non-NFC meanings/keywords: {bad:?}"
    );
}

#[test]
fn nom_metadata_is_valid_json() {
    let db = open_db();
    let mut stmt = db
        .prepare("SELECT id, char, metadata FROM nom_data WHERE metadata IS NOT NULL")
        .unwrap();
    let mut bad = Vec::new();
    for row in stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .unwrap()
    {
        let (id, ch, meta) = row.unwrap();
        if serde_json::from_str::<serde_json::Value>(&meta).is_err() {
            bad.push((id, ch, meta));
            if bad.len() >= 10 {
                break;
            }
        }
    }
    assert!(bad.is_empty(), "invalid JSON metadata: {bad:?}");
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

#[test]
fn curated_readings_have_proper_vietnamese_tone_placement() {
    let db = open_db();
    let expected = [
        ("過", "quá"),
        ("者", "giả"),
        ("果", "quả"),
        ("外", "ngoài"),
        ("作者", "tác giả"),
        ("電話", "điện thoại"),
        ("結果", "kết quả"),
        ("教育", "giáo dục"),
        ("皇帝", "hoàng đế"),
        ("價値", "giá trị"),
        ("划", "hoạch"),
        ("蔽塞", "tế tắc"),
    ];
    for (ch, reading) in expected {
        let actual: String = db
            .query_row("SELECT meaning FROM nom_data WHERE char = ?1", [ch], |r| {
                r.get(0)
            })
            .unwrap_or_else(|e| panic!("lookup {ch}: {e}"));
        assert_eq!(actual, reading, "wrong primary meaning for {ch}");
    }
}

#[test]
fn corrupted_source_entries_are_excluded() {
    let db = open_db();
    for bad in ["𡄰z", "𡗶𡄰z", "省井", "談文話", "遺文產", "市場長"] {
        let exists: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM nom_data WHERE char = ?1)",
                [bad],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!exists, "corrupted entry {bad} should not exist in DB");
    }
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

/// Nôm Na Việt and Han-Viet compounds are searchable with their toneless syllables run
/// together, and the exact two-syllable compound outranks longer phrases.
#[test]
fn toneless_phrase_finds_compound() {
    let db = open_db();
    assert_eq!(top_for(&db, "vietnam*"), "越南");
    assert_eq!(top_for(&db, "quocngu*"), "國語");
    assert_eq!(top_for(&db, "việt* AND nam*"), "越南");
    assert_eq!(top_for(&db, "aihong*"), "哀鴻");
}

/// Rare characters from open-source extensions (hannom-telex, WinVNKey, Unihan kVietnamese)
/// are present and searchable without displacing curated top-1 entries.
#[test]
fn rare_open_source_extensions_are_present() {
    let db = open_db();
    let expected = [
        ("㒰", "toàn"),       // WinVNKey All-Nom-Viet.txt (Ext A)
        ("〇", "linh"),       // WinVNKey All-Han-Viet.txt
        ("𫜶", "trôn"),       // Unicode Unihan kVietnamese (Ext C)
        ("𱵭", "thiêng"),     // rime-han-nom-data hannom-telex.dict.yaml (Ext H)
        ("𱻀", "là"),         // rime-han-nom-data hannom-telex.dict.yaml (Ext H)
        ("係統", "hệ thống"), // WinVNKey TuPhuc-HanViet-DTK.txt
    ];
    for (ch, reading) in expected {
        let actual: String = db
            .query_row("SELECT meaning FROM nom_data WHERE char = ?1", [ch], |r| {
                r.get(0)
            })
            .unwrap_or_else(|e| panic!("lookup rare entry {ch}: {e}"));
        assert_eq!(actual, reading, "wrong meaning for rare entry {ch}");
    }
}
