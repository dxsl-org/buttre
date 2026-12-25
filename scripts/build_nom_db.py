import csv
import json
import sqlite3
import re
import unicodedata
import nom_rime_import
import os

# Reference data lives in the .reference/ directory adjacent to the repo root.
# Clone/download the open-source inputs there before running:
#   .reference/rime-han-nom-data/      → https://github.com/miketvo/rime-ime-han-nom-data (MIT)
#   .reference/hannom-dictionaries/    → WinVNKey Hán-Nôm databases (GPLv2, http://winvnkey.sf.net)
#   .reference/weasel-hannom-keyboard/ → https://github.com/Liu2k5/Weasel_HanNom_Keyboard
#   .reference/rime-nom-viet/          → https://github.com/nomnaviet/rime-nom-viet (MIT, Nôm Na Việt)
#   .reference/unihan/                 → https://www.unicode.org/Public/UCD/latest/ucd/Unihan.zip (Unicode-3.0)
import os as _os, sys as _sys
_SCRIPT_DIR = _os.path.dirname(_os.path.abspath(__file__))
_REPO_ROOT = _os.path.abspath(_os.path.join(_SCRIPT_DIR, ".."))
_REF = _os.path.join(_REPO_ROOT, ".reference")

STANDARD_CSV_PATH  = _os.path.join(_REF, "rime-han-nom-data", "raw-data", "standard-list.csv")
COMBINED_CSV_PATH  = _os.path.join(_REF, "rime-han-nom-data", "raw-data", "combined-list.csv")
HANNOM_TELEX_PATH  = _os.path.join(_REF, "rime-han-nom-data", "hannom-telex.dict.yaml")
DICT_PATH          = _os.path.join(_REF, "hannom-dictionaries", "All-Nom-Viet.txt")
HAN_DICT_PATH      = _os.path.join(_REF, "hannom-dictionaries", "All-Han-Viet.txt")
COMPOUND_TXT_PATH  = _os.path.join(_REF, "hannom-dictionaries", "TuPhuc-HanQNgu-LST.txt")
COMPOUND_DTK_PATH  = _os.path.join(_REF, "hannom-dictionaries", "TuPhuc-HanViet-DTK.txt")
RIME_YAML_PATH     = _os.path.join(_REF, "weasel-hannom-keyboard", "newhannom.dict.yaml")
NOM_NA_VIET_DIR    = _os.path.join(_REF, "rime-nom-viet")
UNIHAN_READINGS    = _os.path.join(_REF, "unihan", "Unihan_Readings.txt")
DB_PATH            = _sys.argv[1] if len(_sys.argv) > 1 else _os.path.join(_REPO_ROOT, "buttre_nom.db")

_CLOSED_OA_OE_TONE_FIX = {
    'ó': ('o', 'á', 'é'),
    'ò': ('o', 'à', 'è'),
    'ỏ': ('o', 'ả', 'ẻ'),
    'õ': ('o', 'ã', 'ẽ'),
    'ọ': ('o', 'ạ', 'ẹ'),
}
_CLOSED_OA_OE_RE = re.compile(r'([óòỏõọ])([ae])([cghimnpt])')

def _fix_closed_oa_oe_tone(reading):
    """Normalize impossible tone placement on closed oa/oe rhymes (e.g. họach → hoạch)."""
    def _repl(m):
        base, a_toned, e_toned = _CLOSED_OA_OE_TONE_FIX[m.group(1)]
        second = a_toned if m.group(2) == 'a' else e_toned
        return base + second + m.group(3)
    return _CLOSED_OA_OE_RE.sub(_repl, reading)

def load_nom_dictionary_strict(path):
    print(f"Loading dictionary from {path}...")
    nom_map = {}
    try:
        with open(path, 'r', encoding='utf-16', errors='replace') as f:
            for line in f:
                line = line.replace('\ufeff', '').strip()
                if not line or line.startswith('#'): continue
                if '#' in line:
                    line = line.split('#', 1)[0].strip()
                parts = line.split()
                if len(parts) < 2: continue
                code_str = parts[0]
                reading = _fix_closed_oa_oe_tone(
                    unicodedata.normalize('NFC', " ".join(parts[1:]).strip().lower())
                )
                if not reading or re.search(r'[^a-zà-ỹđ]', reading, re.I) or any(ord(c) > 0x1EF9 for c in reading):
                    continue
                if code_str.startswith('U+'):
                    try:
                        code_point = int(code_str[2:], 16)
                        char = unicodedata.normalize('NFC', chr(code_point))
                        if not nom_rime_import.is_usable_text(char):
                            continue
                        if char not in nom_map: nom_map[char] = []
                        if reading not in nom_map[char]:
                            nom_map[char].append(reading)
                    except ValueError: pass
    except Exception as e:
        print(f"Error loading dictionary: {e}")
    print(f"Loaded {len(nom_map)} valid characters from dictionary.")
    return nom_map

def remove_tone_marks(text):
    mapping = {
        'à': 'a', 'á': 'a', 'ả': 'a', 'ã': 'a', 'ạ': 'a',
        'ă': 'a', 'ằ': 'a', 'ắ': 'a', 'ẳ': 'a', 'ẵ': 'a', 'ặ': 'a',
        'â': 'a', 'ầ': 'a', 'ấ': 'a', 'ẩ': 'a', 'ẫ': 'a', 'ậ': 'a',
        'è': 'e', 'é': 'e', 'ẻ': 'e', 'ẽ': 'e', 'ẹ': 'e',
        'ê': 'e', 'ề': 'e', 'ế': 'e', 'ể': 'e', 'ễ': 'e', 'ệ': 'e',
        'ì': 'i', 'í': 'i', 'ỉ': 'i', 'ĩ': 'i', 'ị': 'i',
        'ò': 'o', 'ó': 'o', 'ỏ': 'o', 'õ': 'o', 'ọ': 'o',
        'ô': 'o', 'ồ': 'o', 'ố': 'o', 'ổ': 'o', 'ỗ': 'o', 'ộ': 'o',
        'ơ': 'o', 'ờ': 'o', 'ớ': 'o', 'ở': 'o', 'ỡ': 'o', 'ợ': 'o',
        'ù': 'u', 'ú': 'u', 'ủ': 'u', 'ũ': 'u', 'ụ': 'u',
        'ư': 'u', 'ừ': 'u', 'ứ': 'u', 'ử': 'u', 'ữ': 'u', 'ự': 'u',
        'ỳ': 'y', 'ý': 'y', 'ỷ': 'y', 'ỹ': 'y', 'ỵ': 'y',
        'đ': 'd',
    }
    normalized = unicodedata.normalize('NFC', text).lower()
    return "".join(mapping.get(char, char) for char in normalized)

_TONE_MAP = {'s': 0, 'f': 1, 'r': 2, 'x': 3, 'j': 4}
_VOWEL_TONES = {
    'a': 'áàảãạ', 'ă': 'ắằẳẵặ', 'â': 'ấầẩẫậ',
    'e': 'éèẻẽẹ', 'ê': 'ếềểễệ',
    'i': 'íìỉĩị',
    'o': 'óòỏõọ', 'ô': 'ốồổỗộ', 'ơ': 'ớờởỡợ',
    'u': 'úùủũụ', 'ư': 'ứừửữự',
    'y': 'ýỳỷỹỵ',
}
_MODIFIED_VOWELS = set('ăâêôơư')

def simple_telex_to_vietnamese(telex):
    """Convert rime-han-nom-data Telex syllables to NFC Vietnamese (New tone style)."""
    words = telex.split()
    converted_words = []
    for word in words:
        s = word.lower()
        tone = None
        if s:
            if s[-1] == 'z':
                s = s[:-1]
            elif s[-1] in _TONE_MAP:
                tone = _TONE_MAP[s[-1]]
                s = s[:-1]
        s = s.replace('uwow', 'ươ').replace('uow', 'ươ')
        s = s.replace('aw', 'ă').replace('aa', 'â')
        s = s.replace('dd', 'đ')
        s = s.replace('ee', 'ê').replace('oo', 'ô').replace('ow', 'ơ')
        s = s.replace('uw', 'ư')
        if tone is not None:
            chars = list(s)
            vowel_indices = [i for i, c in enumerate(chars) if c in _VOWEL_TONES]
            if vowel_indices:
                # 'u' in 'qu-' and 'i' in 'gi-' belong to the onset when another vowel follows.
                if (
                    len(chars) >= 3
                    and len(vowel_indices) >= 2
                    and vowel_indices[0] == 1
                    and ((chars[0] == 'q' and chars[1] == 'u') or (chars[0] == 'g' and chars[1] == 'i'))
                ):
                    vowel_indices = vowel_indices[1:]

                has_coda = vowel_indices[-1] < len(chars) - 1
                mod_idx = [i for i in vowel_indices if chars[i] in _MODIFIED_VOWELS]
                if mod_idx:
                    # For 'ươ' (both modified), mod_idx[-1] selects 'ơ'.
                    target = mod_idx[-1]
                elif len(vowel_indices) == 1:
                    target = vowel_indices[0]
                elif len(vowel_indices) == 2:
                    v1, v2 = chars[vowel_indices[0]], chars[vowel_indices[1]]
                    if has_coda or (v1, v2) in (('o', 'a'), ('o', 'e'), ('u', 'y')):
                        target = vowel_indices[1]
                    else:
                        target = vowel_indices[0]
                else:
                    target = vowel_indices[1]

                chars[target] = _VOWEL_TONES[chars[target]][tone]
                s = "".join(chars)
        converted_words.append(unicodedata.normalize('NFC', s))
    return " ".join(converted_words)

_OLD_NEW_TONE_PAIRS = (
    ('óa', 'oá'), ('òa', 'oà'), ('ỏa', 'oả'), ('õa', 'oã'), ('ọa', 'oạ'),
    ('óe', 'oé'), ('òe', 'oè'), ('ỏe', 'oẻ'), ('õe', 'oẽ'), ('ọe', 'oẹ'),
    ('úy', 'uý'), ('ùy', 'uỳ'), ('ủy', 'uỷ'), ('ũy', 'uỹ'), ('ụy', 'uỵ'),
)
_IY_PAIRS = (
    ('y', 'i'), ('ý', 'í'), ('ỳ', 'ì'), ('ỷ', 'ỉ'), ('ỹ', 'ĩ'), ('ỵ', 'ị'),
)

def _orthography_variants(reading):
    """Old/New tone placement and i/y variants for matching All-Nom-Viet.txt readings."""
    variants = {reading}
    for old, new in _OLD_NEW_TONE_PAIRS:
        if old in reading: variants.add(reading.replace(old, new))
        if new in reading: variants.add(reading.replace(new, old))
    for y_ch, i_ch in _IY_PAIRS:
        if reading.endswith(y_ch):
            variants.add(reading[:-1] + i_ch)
        elif reading.endswith(i_ch):
            variants.add(reading[:-1] + y_ch)
    return variants

def find_primary_reading(telex, all_readings):
    if not all_readings: return None
    telex_converted = simple_telex_to_vietnamese(telex).lower()
    for reading in all_readings:
        if reading.lower() == telex_converted:
            return reading
    variants = _orthography_variants(telex_converted)
    for reading in all_readings:
        if reading.lower() in variants:
            return reading
    return all_readings[0]

def setup_database(db_path):
    if os.path.exists(db_path):
        try: os.remove(db_path)
        except OSError: pass
    conn = sqlite3.connect(db_path)
    c = conn.cursor()
    c.execute("""
        CREATE TABLE nom_data (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            char TEXT NOT NULL,
            keywords TEXT NOT NULL, 
            meaning TEXT NOT NULL,
            freq INTEGER DEFAULT 0,
            metadata TEXT
        );
    """)
    c.execute("CREATE INDEX idx_keywords ON nom_data(keywords);")
    c.execute("CREATE INDEX idx_freq ON nom_data(freq DESC);")
    c.execute("""
        CREATE VIRTUAL TABLE nom_fts USING fts5(
            keywords,
            content='nom_data',
            content_rowid='id'
        );
    """)
    c.execute("""CREATE TRIGGER nom_ai AFTER INSERT ON nom_data BEGIN
        INSERT INTO nom_fts(rowid, keywords) VALUES (new.id, new.keywords);
    END;""")
    c.execute("""CREATE TRIGGER nom_ad AFTER DELETE ON nom_data BEGIN
        INSERT INTO nom_fts(nom_fts, rowid, keywords) VALUES('delete', old.id, old.keywords);
    END;""")
    c.execute("""CREATE TRIGGER nom_au AFTER UPDATE ON nom_data BEGIN
        INSERT INTO nom_fts(nom_fts, rowid, keywords) VALUES('delete', old.id, old.keywords);
        INSERT INTO nom_fts(rowid, keywords) VALUES (new.id, new.keywords);
    END;""")
    conn.commit()
    return conn

def get_unicode_hex_string(text):
    if not text: return ""
    return " ".join([f"U+{ord(c):04X}" for c in text])

# GLOBAL TRACKER
existing_chars = set()

def insert_entry(c, char, meaning, freq, metadata_type="imported"):
    char = unicodedata.normalize('NFC', char)
    meaning = unicodedata.normalize('NFC', meaning)
    if char in existing_chars or not nom_rime_import.is_usable_text(char):
        return False

    unsigned = remove_tone_marks(meaning)
    keywords = " ".join(dict.fromkeys(f"{meaning} {unsigned}".split()))
    u_hex = get_unicode_hex_string(char)
    metadata = json.dumps({"u": u_hex, "type": metadata_type}, ensure_ascii=False)

    c.execute("INSERT INTO nom_data (char, keywords, meaning, freq, metadata) VALUES (?, ?, ?, ?, ?)",
                (char, keywords, meaning, freq, metadata))
    existing_chars.add(char)
    return True

def insert_multi_reading_entry(c, char, readings, freq, metadata_type="imported"):
    """Insert a character/compound not yet in `existing_chars` with one or more readings."""
    char = unicodedata.normalize('NFC', char)
    if char in existing_chars or not nom_rime_import.is_usable_text(char) or not readings:
        return False

    clean = []
    for r in readings:
        r = _fix_closed_oa_oe_tone(unicodedata.normalize('NFC', r.strip().lower()))
        if not r or r in clean:
            continue
        clean.append(r)
    if not clean:
        return False

    primary = clean[0]
    kw_tokens = []
    for r in clean:
        kw_tokens.append(r)
        kw_tokens.append(remove_tone_marks(r))
    keywords = " ".join(dict.fromkeys(" ".join(kw_tokens).split()))
    u_hex = get_unicode_hex_string(char)
    meta = {"u": u_hex, "type": metadata_type}
    if len(clean) > 1:
        meta["alt"] = clean[1:]
    metadata = json.dumps(meta, ensure_ascii=False)

    c.execute("INSERT INTO nom_data (char, keywords, meaning, freq, metadata) VALUES (?, ?, ?, ?, ?)",
              (char, keywords, primary, freq, metadata))
    existing_chars.add(char)
    return True

def process_csv(csv_path, nom_map, conn, base_freq_single=20000, base_freq_compound=5000):
    print(f"Processing CSV from {csv_path}...")
    c = conn.cursor()
    imported = 0
    skipped = 0

    # utf-8-sig: the upstream CSVs start with a BOM that would otherwise glue U+FEFF onto the first character.
    with open(csv_path, 'r', encoding='utf-8-sig') as f:
        reader = csv.reader(f)
        for row in reader:
            if len(row) < 3: continue

            char_text = unicodedata.normalize('NFC', row[0].strip())
            if not char_text or char_text in existing_chars: continue
            if not nom_rime_import.is_usable_text(char_text):
                skipped += 1
                continue

            telex = row[1].strip()
            rank_str = row[2].strip()
            n_han = nom_rime_import.han_count(char_text)
            is_compound = n_han > 1
            try: rank = int(rank_str)
            except ValueError: rank = 9999

            if is_compound:
                vietnamese_text = simple_telex_to_vietnamese(telex)
                if len(vietnamese_text.split()) != n_han:
                    skipped += 1
                    continue
                freq = max(1, base_freq_compound - rank)
                if insert_entry(c, char_text, vietnamese_text, freq, "compound"):
                    imported += 1
            else:
                # Single character (including single char + reading mark U+16FF0/U+16FF1 or IVS)
                if char_text in nom_map:
                    all_readings = nom_map[char_text]
                    primary = find_primary_reading(telex, all_readings)
                    kw_tokens = []
                    for r in all_readings:
                        kw_tokens.append(r.lower())
                        kw_tokens.append(remove_tone_marks(r))
                    keywords = " ".join(dict.fromkeys(" ".join(kw_tokens).split()))
                    u_hex = get_unicode_hex_string(char_text)
                    alt = [r for r in all_readings if r != primary]
                    metadata = json.dumps({"u": u_hex, "alt": alt}, ensure_ascii=False)
                    freq = max(10000, base_freq_single - rank)

                    c.execute("INSERT INTO nom_data (char, keywords, meaning, freq, metadata) VALUES (?, ?, ?, ?, ?)",
                              (char_text, keywords, primary, freq, metadata))
                    existing_chars.add(char_text)
                    imported += 1
                elif len(char_text) > 1:
                    # Single base ideograph carrying a Nôm reading mark (e.g. 女𖿱, 乙𖿱)
                    vietnamese_text = simple_telex_to_vietnamese(telex)
                    if len(vietnamese_text.split()) != 1:
                        skipped += 1
                        continue
                    freq = max(10000, base_freq_single - rank)
                    if insert_entry(c, char_text, vietnamese_text, freq, "single_marked"):
                        imported += 1
                else:
                    skipped += 1

    conn.commit()
    print(f"  Finished CSV: +{imported} entries. Skipped {skipped}.")

def process_text_compound(txt_path, conn, base_freq=3000):
    print(f"Processing Compound List from {txt_path}...")
    c = conn.cursor()
    count = 0
    skipped = 0
    try:
        with open(txt_path, 'r', encoding='utf-16', errors='replace') as f:
            for line in f:
                line = line.strip()
                if not line or line.startswith('#'): continue
                parts = line.split()
                if len(parts) < 2: continue
                char_text = unicodedata.normalize('NFC', parts[0])
                meaning = unicodedata.normalize('NFC', " ".join(parts[1:]).strip(".,;!?"))
                if not nom_rime_import.is_usable_text(char_text):
                    skipped += 1
                    continue
                # Drop corrupted entries whose syllable count mismatches character count (e.g. 談文話 → đàm thoại).
                if nom_rime_import.han_count(char_text) != len(meaning.split()):
                    skipped += 1
                    continue

                if insert_entry(c, char_text, meaning, base_freq, "han_compound"):
                    count += 1
        conn.commit()
        print(f"  Finished Text List: +{count} compounds. Skipped {skipped}.")
    except Exception as e:
        print(f"Error processing compound list: {e}")

def _clean_rime_meaning(viet):
    """Strip Rime annotations, parenthetical glosses, and stray punctuation."""
    viet = re.sub(r'※.*$', '', viet)
    viet = re.sub(r'（[^）]*）', '', viet)
    viet = re.sub(r'\([^)]*\)', '', viet)
    viet = re.sub(r'\s+', ' ', viet).strip()
    viet = viet.strip('.,;!?…；。！？"\'')
    return unicodedata.normalize('NFC', viet)

def process_rime_yaml(yaml_path, conn, base_freq=4000):
    """
    Mines compound words from Rime YAML comments.
    Format example: 𰨂\tthoⓥ 茹𰨂 nhà thờ, 𰨂供 thờ cúng\t12345
    """
    print(f"Mining Rime Dictionary from {yaml_path}...")
    c = conn.cursor()
    count = 0
    skipped = 0

    try:
        with open(yaml_path, 'r', encoding='utf-8') as f:
            for line in f:
                if 'ⓥ' not in line: continue

                # Split tab-separated Rime columns first so trailing frequency weights never leak into meanings.
                cols = line.rstrip('\r\n').split('\t')
                if len(cols) < 2 or 'ⓥ' not in cols[1]: continue
                desc = cols[1].split('ⓥ', 1)[1]
                # Remove inline ※... annotations (e.g. ※𡨸翻音).
                desc = re.sub(r'※[^\t,;；|]*', '', desc)

                for phrase in re.split(r'[,|；;]', desc):
                    phrase = re.sub(r'^[⇔ⓗⓥ\s]+', '', phrase.strip()).strip()
                    if not phrase: continue

                    tokens = phrase.split()
                    if len(tokens) < 2: continue

                    nom_cand = unicodedata.normalize('NFC', tokens[0])
                    if not nom_rime_import.is_usable_text(nom_cand):
                        skipped += 1
                        continue
                    n_han = nom_rime_import.han_count(nom_cand)
                    if n_han <= 1:
                        continue

                    viet_cand = _clean_rime_meaning(" ".join(tokens[1:]))
                    if not viet_cand or re.search(r'[^a-zA-ZÀ-ỹĐđ\s\-]', viet_cand):
                        skipped += 1
                        continue
                    syllables = [s for s in re.split(r'[\s\-]+', viet_cand) if s]
                    if len(syllables) != n_han:
                        skipped += 1
                        continue

                    if insert_entry(c, nom_cand, viet_cand, base_freq, "mined_rime"):
                        count += 1

        conn.commit()
        print(f"  Mined Rime List: +{count} new compounds. Skipped {skipped}.")

    except Exception as e:
        print(f"Error processing Rime YAML: {e}")


def process_hannom_telex_yaml(yaml_path, conn, base_freq_single=4500, base_freq_compound=1100):
    """Import missing rare singles/IVS/compounds from rime-han-nom-data's hannom-telex.dict.yaml (MIT)."""
    print(f"Processing hannom-telex YAML from {yaml_path}...")
    grouped = {}
    body = False
    with open(yaml_path, 'r', encoding='utf-8') as f:
        for line in f:
            if not body:
                if line.startswith('...'):
                    body = True
                continue
            if not line.strip() or line.startswith('#'):
                continue
            cols = line.rstrip('\r\n').split('\t')
            if len(cols) < 2:
                continue
            ch = unicodedata.normalize('NFC', cols[0].strip())
            if not nom_rime_import.is_usable_text(ch) or ch in existing_chars:
                continue
            viet = simple_telex_to_vietnamese(cols[1].strip())
            if not viet or re.search(r'[^a-zà-ỹđ\s\-]', viet, re.I) or any(ord(c) > 0x1EF9 for c in viet):
                continue
            if len(viet.split()) != nom_rime_import.han_count(ch):
                continue
            grouped.setdefault(ch, [])
            if viet not in grouped[ch]:
                grouped[ch].append(viet)

    c = conn.cursor()
    added = 0
    for ch, readings in grouped.items():
        n_han = nom_rime_import.han_count(ch)
        freq = base_freq_single if n_han == 1 else base_freq_compound
        kind = "hannom_telex_rare" if n_han == 1 else "hannom_telex_compound"
        if insert_multi_reading_entry(c, ch, readings, freq, kind):
            added += 1
    conn.commit()
    print(f"  Finished hannom-telex YAML: +{added} new entries.")

def process_uplus_rare_singles(nom_map, conn, freq, metadata_type, label):
    """Insert valid single characters from a WinVNKey U+ dictionary that are not yet in the DB."""
    print(f"Importing missing rare singles from {label}...")
    c = conn.cursor()
    added = 0
    for ch, readings in nom_map.items():
        if ch in existing_chars or nom_rime_import.han_count(ch) != 1:
            continue
        if insert_multi_reading_entry(c, ch, readings, freq, metadata_type):
            added += 1
    conn.commit()
    print(f"  Finished {label}: +{added} rare singles.")

def process_unihan_vietnamese(unihan_path, conn, freq=4000):
    """Import missing characters with official Unicode Unihan kVietnamese readings (Unicode-3.0)."""
    print(f"Processing Unicode Unihan kVietnamese from {unihan_path}...")
    c = conn.cursor()
    added = 0
    with open(unihan_path, 'r', encoding='utf-8') as f:
        for line in f:
            if line.startswith('#'):
                continue
            parts = line.rstrip('\n').split('\t')
            if len(parts) < 3 or parts[1] != 'kVietnamese':
                continue
            try:
                ch = unicodedata.normalize('NFC', chr(int(parts[0][2:], 16)))
            except ValueError:
                continue
            if ch in existing_chars or not nom_rime_import.is_usable_text(ch):
                continue
            readings = []
            for r in parts[2].split():
                r = _fix_closed_oa_oe_tone(unicodedata.normalize('NFC', r.lower()))
                if not r or re.search(r'[^a-zà-ỹđ]', r, re.I) or any(ord(x) > 0x1EF9 for x in r):
                    continue
                if r not in readings:
                    readings.append(r)
            if insert_multi_reading_entry(c, ch, readings, freq, "unihan_kvietnamese"):
                added += 1
    conn.commit()
    print(f"  Finished Unihan kVietnamese: +{added} entries.")

def process_dtk_compounds(txt_path, conn, base_freq=1100):
    """Import missing Hán-Việt compounds from WinVNKey TuPhuc-HanViet-DTK.txt (multi-reading CSV-in-col2)."""
    print(f"Processing DTK Han-Viet compounds from {txt_path}...")
    c = conn.cursor()
    added = 0
    skipped = 0
    try:
        with open(txt_path, 'r', encoding='utf-16', errors='replace') as f:
            for line in f:
                line = line.replace('\ufeff', '').strip()
                if not line or line.startswith('#'):
                    continue
                if '#' in line:
                    line = line.split('#', 1)[0].strip()
                parts = line.split(None, 1)
                if len(parts) < 2:
                    continue
                ch = unicodedata.normalize('NFC', parts[0])
                if ch in existing_chars or not nom_rime_import.is_usable_text(ch):
                    continue
                n_han = nom_rime_import.han_count(ch)
                if n_han < 2:
                    continue
                raw_r = re.sub(r'\([^)]*\)', '', parts[1].replace('"', ''))
                readings = []
                for r in raw_r.split(','):
                    r = _fix_closed_oa_oe_tone(
                        unicodedata.normalize('NFC', re.sub(r'\s+', ' ', r.strip().lower()))
                    ).strip('.,;!?')
                    if not r or re.search(r'[^a-zà-ỹđ\s\-]', r, re.I) or any(ord(x) > 0x1EF9 for x in r):
                        continue
                    sylls = [s for s in re.split(r'[\s\-]+', r) if s]
                    if len(sylls) != n_han:
                        continue
                    if r not in readings:
                        readings.append(r)
                if not readings:
                    skipped += 1
                    continue
                if insert_multi_reading_entry(c, ch, readings, base_freq, "han_compound_dtk"):
                    added += 1
        conn.commit()
        print(f"  Finished DTK Han-Viet compounds: +{added} compounds. Skipped {skipped}.")
    except Exception as e:
        print(f"Error processing DTK compound list: {e}")


def main():
    if not os.path.exists(DICT_PATH):
        print(f"Dictionary file not found at {DICT_PATH}")
        return

    nom_map = load_nom_dictionary_strict(DICT_PATH)
    conn = setup_database(DB_PATH)
    
    # 1. Standard List (Priority) -> Coverage & Freq
    process_csv(STANDARD_CSV_PATH, nom_map, conn, base_freq_single=20000, base_freq_compound=8000)
    
    # 2. Combined List (Extension)
    process_csv(COMBINED_CSV_PATH, nom_map, conn, base_freq_single=15000, base_freq_compound=4000)
    
    # 3. Rime Mining (Nôm Thuần Việt Compounds - High Value) -> Tier 3A (Above Han-Viet)
    if os.path.exists(RIME_YAML_PATH):
        process_rime_yaml(RIME_YAML_PATH, conn, base_freq=3500)
        
    # 4. Han-Viet Compounds (Lower Priority) -> Tier 3B
    if os.path.exists(COMPOUND_TXT_PATH):
        process_text_compound(COMPOUND_TXT_PATH, conn, base_freq=3000)

    # 5. Nôm Na Việt (rime-nom-viet) -> new chars/compounds below every curated tier,
    #    extra readings for the curated ones.
    merge_nom_na_viet(conn)

    # Refresh global dedup tracker with entries inserted by merge_nom_na_viet.
    existing_chars.update(r[0] for r in conn.execute("SELECT char FROM nom_data"))

    # 6. Open-source rare character & compound extensions (strictly below Nôm Na Việt singles
    #    [5000..9900] and curated compounds [3000+] so existing rankings stay untouched).
    if os.path.exists(HANNOM_TELEX_PATH):
        process_hannom_telex_yaml(HANNOM_TELEX_PATH, conn, base_freq_single=4500, base_freq_compound=1100)

    process_uplus_rare_singles(nom_map, conn, freq=4200, metadata_type="winvnkey_nom_rare", label="All-Nom-Viet.txt")

    if os.path.exists(UNIHAN_READINGS):
        process_unihan_vietnamese(UNIHAN_READINGS, conn, freq=4000)
    else:
        print(f"Skipping Unicode Unihan: {UNIHAN_READINGS} not found")

    if os.path.exists(HAN_DICT_PATH):
        han_map = load_nom_dictionary_strict(HAN_DICT_PATH)
        process_uplus_rare_singles(han_map, conn, freq=3600, metadata_type="winvnkey_han_rare", label="All-Han-Viet.txt")

    if os.path.exists(COMPOUND_DTK_PATH):
        process_dtk_compounds(COMPOUND_DTK_PATH, conn, base_freq=1100)

    nom_rime_import.add_joined_keywords(conn, remove_tone_marks)
    # Next-word suggestions look up compounds by their leading characters.
    conn.execute("CREATE INDEX idx_char ON nom_data(char);")
    conn.execute("INSERT INTO nom_fts(nom_fts) VALUES('rebuild');")
    conn.commit()
    conn.execute("VACUUM;")
    total = conn.execute("SELECT COUNT(*) FROM nom_data").fetchone()[0]
    conn.close()
    print(f"\nFinal DB built with Total {total} entries.")


def merge_nom_na_viet(conn):
    path = _os.path.join(NOM_NA_VIET_DIR, "nom_viet.dict.yaml")
    if not _os.path.exists(path):
        print(f"Skipping Nôm Na Việt: {path} not found")
        return
    # Cross-check our telex reader against upstream's own quốc ngữ → telex converter.
    _sys.path.insert(0, _os.path.join(NOM_NA_VIET_DIR, "scripts"))
    from analyze_pua import qn_to_telex

    readings, stats = nom_rime_import.group_readings(path, verify=qn_to_telex)
    added, enriched = nom_rime_import.merge(conn, readings, remove_tone_marks)
    print(f"  Nôm Na Việt: {stats}; +{added} entries, {enriched} curated entries gained readings.")

if __name__ == "__main__":
    main()
