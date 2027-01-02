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
fn hmong_viet_letters_without_tone_marks() {
    check(
        "hmong_viet",
        &[
            // Tones are final letters k/l/s/r/v/x/z: never swallowed.
            ("Hmoongz", "Hmôngz"),
            ("Ntowuwr", "Ntơưr"),
            ("Vieex", "Viêx"),
            ("Nangz", "Nangz"),
            ("pleeuz", "plêuz"),
            ("Caauv", "Câuv"),
            ("ziv", "ziv"),
            ("txir", "txir"),
            ("pus", "pus"),
            ("ddangs", "đangs"),
            ("Chuoos", "Chuôs"),
            // A mark applies only directly after its target; doubling undoes.
            ("nav", "nav"),
            ("oww", "ow"),
        ],
    );
}

#[test]
fn taynguyen_follows_dega() {
    check(
        "taynguyen",
        &[
            ("exdeh", "ĕdeh"),
            ("Exdeh", "Ĕdeh"),
            ("ewdeh", "ĕdeh"),
            ("ddak", "đak"),
            ("ddaxk", "đăk"),
            ("ddawk", "đăk"),
            // No tones: s/f/r/j are plain letters, never swallowed.
            ("kar", "kar"),
            ("Bahnar", "Bahnar"),
            ("hjans", "hjans"),
            // Letters of the Êđê/Jrai/Bahnar alphabets.
            ("bbuon", "ƀuon"),
            ("ccar", "čar"),
            ("nnu", "ñu"),
            ("uu", "ư"),
            ("uwn", "ưn"),
            // Breve on x, stacked over circumflex/horn as base + U+0306.
            ("ix", "ĭ"),
            ("hoxk", "hŏk"),
            ("muxn", "mŭn"),
            ("yx", "y\u{306}"),
            ("aax", "â\u{306}"),
            ("eex", "ê\u{306}"),
            ("oox", "ô\u{306}"),
            ("owx", "ơ\u{306}"),
            ("uuxn", "ư\u{306}n"),
            ("uwxn", "ư\u{306}n"),
            ("Eex", "Ê\u{306}"),
            // Circumflex on i/u, then breve.
            ("i^", "î"),
            ("u^", "û"),
            ("i^x", "î\u{306}"),
            ("U^", "Û"),
            // Grave on backtick.
            ("a`", "à"),
            ("e`", "è"),
            ("oo`", "ồ"),
            ("ow`", "ờ"),
            ("uu`", "ừ"),
            // A mark applies only directly after its target.
            ("ana", "ana"),
            ("aan", "ân"),
            ("dad", "dad"),
            ("bab", "bab"),
            ("exe", "ĕe"),
            ("ama^", "ama^"),
            // Symbol keys stay punctuation where no rule applies; doubling undoes.
            ("b^", "b^"),
            ("^a", "^a"),
            ("hi`.", "hi`."),
            ("i^^", "i^"),
            ("a``", "a`"),
            ("uuu", "uu"),
        ],
    );
}

#[test]
fn muong_tay_nung_is_telex_without_spell_check() {
    check(
        "muong_tay_nung",
        &[("tayf", "tày"), ("bban", "bban"), ("ddak", "đak")],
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
            // NiDA per xkb kh(basic).
            ("z", "ឋ"),
            ("Z", "ឍ"),
            ("]", "ឪ"),
            ("{", "ឿ"),
            ("}", "ឧ"),
            ("kA", "កាំ"),
            ("kS", "កៃ"),
            ("k/", "ក៊"),
            ("k.", "ក។"),
            ("2026", "២០២៦"),
            ("k@", "កៗ"),
            ("$", "៛"),
        ],
    );
}

#[test]
fn khmer_nida_altgr_layers() {
    let mut keyboard = KeyboardBuilder::new()
        .with_config(load("khmer"))
        .build()
        .unwrap();
    assert_eq!(keyboard.altgr_text('k', false), Some("ឝ"));
    assert_eq!(keyboard.altgr_text('b', false), Some("ឞ"));
    assert_eq!(keyboard.altgr_text('1', false), Some("\u{200C}")); // ZWNJ
    assert_eq!(keyboard.altgr_text('.', false), Some(".")); // Latin period
    assert_eq!(keyboard.altgr_text('1', true), Some("៱")); // Lek Attak 1
    assert_eq!(keyboard.altgr_text('q', true), Some("᧠"));
    assert_eq!(keyboard.altgr_text('y', false), None); // empty in NiDA
                                                       // A resolved glyph composes into the native word like any other key.
    for ch in ['k', 'a', 'ឝ', '\u{200C}'] {
        keyboard.process(ch).unwrap();
    }
    assert_eq!(keyboard.buffer(), "កាឝ\u{200C}");
}

#[test]
fn cham_latin_letters() {
    check(
        "cham",
        &[
            ("kaw", "kă"),
            ("Kaw", "Kă"),
            ("nyu", "ñu"),
            ("Nyu", "Ñu"),
            ("kev", "kĕ"),
            ("hiv", "hĭ"),
            ("ana", "ana"),
        ],
    );
}

#[test]
fn tai_viet_sil_tai_dam_layout() {
    // Words from the Tai Dam sample text on r12a.github.io/scripts/tavt/blt.
    check(
        "tai_viet",
        &[
            ("k", "ꪀ"), // LOW KO
            ("K", "ꪁ"), // HIGH KO
            ("kk", "ꪂ"),
            ("KK", "ꪃ"),
            ("gg", "ꪆ"), // NGO + g → GO
            ("rr", "ꪦ"), // MAI EK + r → RO
            ("Hud", "ꪭꪴꪒ"),
            ("ETIG", "ꪹꪕꪸꪉ"), // prefix vowel UEA typed first
            ("siG", "ꪎꪲꪉ"),
            ("zzk", "ꪮꪮꪀ"),
            ("K[", "ꪁꪷ"),
            ("Yh", "ꪻꪬ"),
            ("k{b", "ꪀꪾꪚ"),
            ("EC[G", "ꪹꪋꪷꪉ"),
            ("TzJ", "ꪕꪮꪥ"),
            ("kr", "ꪀ꪿"),  // MAI EK
            ("k!", "ꪀꫀ"), // Shift+1: MAI NUENG
            ("~", "ꫛ"),
        ],
    );
}

#[test]
fn cham_akhar_thrah_chamkey_layout() {
    check(
        "cham_akhar_thrah",
        &[
            ("m", "ꨟ"), // MUE: nasal, inherent ɨ
            ("M", "ꨠ"), // MA: nasal, inherent a
            ("n", "ꨗ"),
            ("N", "ꨘ"),
            ("x", "ꨦ"), // SSA
            ("s", "ꨧ"), // SA
            ("f", "ꨜ"), // PHA
            ("P", "ꨛ"), // PPA
            ("K", "ꨇ"),
            ("KK", "ꨇꨇ"), // two Shift keys, not the "kk" final
            ("kk", "ꩀ"),
            ("gg", "ꩁ"),
            ("ww", "ꩁ"),
            ("qq", "ꩂ"),
            ("cc", "ꩄ"),
            ("tt", "ꩅ"),
            ("nn", "ꩆ"),
            ("pp", "ꩇ"),
            ("xx", "ꩋ"),
            ("zz", "ꨒ"),
            ("nd", "ꨙ"),
            ("mb", "ꨡ"),
            ("1", "꩑"),
            // Words from the Eastern Cham sample on r12a.github.io/scripts/cham/cjm.
            ("D.M!", "ꨖꩌꨠꨩ"),
            ("tO&s.", "ꨓꨯꨮꨧꩌ"),
            ("aKrr", "ꨀꨇꩉ"), // akhar
            ("c.", "ꨌꩌ"),     // cam
            ("kY", "ꨆꨳ"),    // medial YA
            ("k#", "ꨆꨪ"),     // Shift+3: vowel sign I
        ],
    );
}

#[test]
fn lahu_keyman_tone_keys() {
    check(
        "lahu",
        &[
            // Shift+; arrives as ':' and Shift+/ as '?' (US layout).
            ("La:hu/", "Laˇhuˍ"),
            ("ca;", "caˬ"),
            ("ve?", "veˉ"),
            ("ma[", "maꞈ"),
            ("ma{", "maˆ"),
            ("cheh", "cheh"),
            ("A\\", "A?"),
            ("A|", "A:"),
        ],
    );
    let keyboard = KeyboardBuilder::new()
        .with_config(load("lahu"))
        .build()
        .unwrap();
    assert_eq!(keyboard.altgr_text('\'', false), Some("|"));
    assert_eq!(keyboard.altgr_text(';', false), Some(";"));
    assert_eq!(keyboard.altgr_text('/', false), Some("/"));
    assert_eq!(keyboard.altgr_text('\\', false), Some("\\"));
}

#[test]
fn raglay_khanh_hoa_orthography() {
    // Words from the Khánh Hòa Raglay textbook ("Vungã Sanãq Raglai", Issue #9).
    check(
        "raglay",
        &[
            // Core consonants, digraphs/trigraphs, and w-words (no aw → ă!).
            ("Bowc", "Bơc"),
            ("Cowu", "Cơu"),
            ("Wa", "Wa"),
            ("Awowi", "Awơi"),
            ("Wano", "Wano"),
            ("Wanaxiq", "Wanãiq"),
            ("yawa", "yawa"),
            ("lawa", "lawa"),
            ("Chuwq", "Chưq"),
            ("Chhong", "Chhong"),
            ("Dhai", "Dhai"),
            ("Djaq", "Djaq"),
            // -r consonant & coda stay literal (never swallowed as hook tone).
            ("sara", "sara"),
            ("Cra", "Cra"),
            ("Jhar", "Jhar"),
            ("POWR", "PƠR"),
            ("Amraf", "Amrà"),
            // uơ + coda stays uơ, while ươ + coda is typed uwow / uuow.
            ("Huowiq", "Huơiq"),
            ("Tupuowl", "Tupuơl"),
            ("Vuowl", "Vuơl"),
            ("Luwowt", "Lươt"),
            ("Luuowt", "Lươt"),
            // Grave (long vowel): f or `.
            ("Ddowfq", "Đờq"),
            ("Ddow`q", "Đờq"),
            ("Gajifq", "Gajìq"),
            ("Jafq", "Jàq"),
            ("Afq", "Àq"),
            ("A`q", "Àq"),
            ("Padbofq", "Padbòq"),
            ("Sufq", "Sùq"),
            ("hefq", "hèq"),
            // Tilde (short nasal): x or ~.
            ("Vungax", "Vungã"),
            ("Sanaxq", "Sanãq"),
            ("Naxu", "Nãu"),
            ("Vhowxn", "Vhỡn"),
            ("Ghowxng", "Ghỡng"),
            ("Nhux", "Nhũ"),
            ("Amax", "Amã"),
            ("Angixn", "Angĩn"),
            ("A~iq", "Ãiq"),
            ("Samataxh", "Samatãh"),
            ("Liniaxu", "Liniãu"),
            ("manuxiq", "manũiq"),
            ("Thow~i", "Thỡi"),
            // Hyphenated & multi-word Raglay phrases from the textbook.
            ("Sa-azq", "Sa-ảq"),
            ("La-Owt", "La-Ơt"),
            ("Amax si anazq lacowi", "Amã si anảq lacơi"),
            // Hook (long nasal): z — polysyllabic words place mark on adjacent vowel.
            ("Dahnozq", "Dahnỏq"),
            ("Anazq", "Anảq"),
            ("Langhizq", "Langhỉq"),
            ("Mozq", "Mỏq"),
            ("Annezh", "Annẻh"),
            // Question mark at sentence end is never consumed.
            ("ai?", "ai?"),
            ("Hayow?", "Hayơ?"),
            ("Hadu?", "Hadu?"),
            // Doubling undoes transforms & symbol triggers.
            ("oww", "ow"),
            ("a``", "a`"),
            ("a~~", "a~"),
        ],
    );
}
