//! Golden typing tests for the shipped ethnic-language keyboards
//! (`keyboards/*.toml`), driven through the same `Keyboard` the IMEs build.
//!
//! Each case is one word typed key by key; the composition must equal the
//! expected text exactly. A failure here means a keyboard file or the engine
//! changed what a user of that language sees on screen.

use buttre_core::keyboard::{Config, KeyboardBuilder};

fn load(id: &str) -> Config {
    let path = format!("{}/../../keyboards/{id}.toml", env!("CARGO_MANIFEST_DIR"));
    Config::load(&path).unwrap_or_else(|e| panic!("{id}.toml: {e}"))
}

fn type_word(config: &Config, word: &str) -> String {
    let mut keyboard = KeyboardBuilder::new()
        .with_config(config.clone())
        .build()
        .unwrap();
    for ch in word.chars() {
        keyboard.process(ch).unwrap();
    }
    keyboard.buffer().to_string()
}

fn check(id: &str, cases: &[(&str, &str)]) {
    let config = load(id);
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|&(keys, want)| {
            let got = type_word(&config, keys);
            (got != want).then(|| format!("{keys:?}: want {want:?}, got {got:?}"))
        })
        .collect();
    assert!(failures.is_empty(), "{id}:\n{}", failures.join("\n"));
}

#[test]
fn every_shipped_keyboard_loads() {
    let dir = format!("{}/../../keyboards", env!("CARGO_MANIFEST_DIR"));
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "toml") {
            Config::load(path.to_str().unwrap())
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        }
    }
}

#[test]
fn hmong_rpa_keeps_every_letter() {
    check(
        "hmong",
        &[
            ("hma", "hma"),
            ("pla", "pla"),
            ("mlom", "mlom"),
            ("hmoob", "hmoob"),
            ("Hmoob", "Hmoob"),
            ("nplooj", "nplooj"),
            ("ntxhais", "ntxhais"),
            ("txiv", "txiv"),
            ("nrog", "nrog"),
        ],
    );
}

#[test]
fn taynguyen_composes_non_vietnamese_syllables() {
    check(
        "taynguyen",
        &[
            ("ewdeh", "ĕdeh"),
            ("Ewdeh", "Ĕdeh"),
            ("ddak", "đak"),
            ("ddawk", "đăk"),
            // No tones: s/f/r/x/j are plain letters, never swallowed.
            ("kar", "kar"),
            ("bix", "bix"),
            ("Bahnar", "Bahnar"),
            ("hjans", "hjans"),
        ],
    );
}

#[test]
fn muong_tay_nung_composes_b_stroke() {
    check(
        "muong_tay_nung",
        &[("bban", "ƀan"), ("Bbawn", "Ƀăn"), ("tayf", "tày")],
    );
}

#[test]
fn thai_latin_telex_base() {
    check("thai", &[("thaif", "thài"), ("ddam", "đam")]);
}

#[test]
fn khmer_nida_layers() {
    check(
        "khmer",
        &[
            ("k", "ក"),
            ("K", "គ"),  // Shift layer: series-2 consonant
            ("kU", "កូ"), // Shift layer: dependent vowel
            ("kaH", "កាះ"),
            ("kjk", "ក្ក"), // coeng subscript
            ("k;", "កើ"), // mapped punctuation key composes
            ("k'", "ក់"),
            ("k\"", "ក៉"), // Shift+' arrives as '"'
            // A Khmer word has no spaces: well past the Vietnamese syllable cap.
            ("kakakakakakakakakaka", "កាកាកាកាកាកាកាកាកាកា"),
        ],
    );
}

#[test]
fn cham_latin_breve() {
    check("cham", &[("kaw", "kă"), ("Kaw", "Kă")]);
}

#[test]
fn cham_akhar_thrah_code_points() {
    check(
        "cham_akhar_thrah",
        &[
            ("m", "ꨠ"),   // U+AA20 MA
            ("s", "ꨧ"),   // U+AA27 SA
            ("K", "ꨇ"),   // U+AA07 KHA
            ("P", "ꨜ"),   // U+AA1C PHA
            ("KK", "ꨇꨇ"), // two Shift keys, not the "kk" final
            ("kU", "ꨆꨭ"),  // U+AA2D vowel sign U
            ("kO", "ꨆꨯ"), // U+AA2F vowel sign O
            ("kk", "ꩀ"),  // U+AA40 final K
            ("cc", "ꩄ"),  // U+AA44 final CH
            ("tt", "ꩅ"),  // U+AA45 final T
            ("nn", "ꩆ"),  // U+AA46 final N
            ("pp", "ꩇ"),  // U+AA47 final P
            ("ss", "ꩋ"),  // U+AA4B final SS
            ("qq", "ꩂ"),  // U+AA42 final NG
            ("1", "꩑"),
        ],
    );
}
