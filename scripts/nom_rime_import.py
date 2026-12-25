"""Merge the Nôm Na Việt RIME dictionary (rime-nom-viet, MIT) into buttre_nom.db.

Source: https://github.com/nomnaviet/rime-nom-viet — `nom_viet.dict.yaml`, rows
`text<TAB>telex<TAB>weight[<TAB>comment]`. Its telex puts each tone key right
after the vowel it marks ("hoafn" → hoàn, "tuwowrng" → tưởng), one space
between syllables.

Rows are grouped per text: an entry already built from the curated sources
keeps its rank and only gains the extra readings as search keywords; a new
text is inserted below every curated tier (singles < 10000, compounds < 3000),
so the curated ordering users know is unchanged.

Rows whose text holds a Private Use Area code point are skipped: no standard
font draws them (the integrity test rejects PUA candidates).
"""

import json
import re
import unicodedata

TONE_MARKS = {"s": "\u0301", "f": "\u0300", "r": "\u0309", "x": "\u0303", "j": "\u0323"}
VOWELS = set("aăâeêioôơuưy")
DOUBLES = {("d", "d"): "đ", ("a", "a"): "â", ("e", "e"): "ê", ("o", "o"): "ô"}
HORN = {"a": "ă", "o": "ơ", "u": "ư"}

# Unicode 17 CJK Extension J — newer than most Python Unicode databases.
EXT_J = range(0x323B0, 0x33480)
READING_MARKS = (0x16FF0, 0x16FF1)
# The 12 Unicode CJK Unified Ideographs located inside the Compatibility block (NFC-stable).
COMPAT_UNIFIED = {
    0xFA0E, 0xFA0F, 0xFA11, 0xFA13, 0xFA14, 0xFA1F,
    0xFA21, 0xFA23, 0xFA24, 0xFA27, 0xFA28, 0xFA29,
}


def telex_syllable_to_qn(code):
    """One rime-nom-viet telex syllable → quốc ngữ, or None if it is not clean telex."""
    out = []
    tone = None
    for ch in code:
        prev = out[-1] if out else ""
        if (prev, ch) in DOUBLES:
            out[-1] = DOUBLES[(prev, ch)]
        elif ch == "w":
            if prev not in HORN:
                return None
            out[-1] = HORN[prev]
            # "uow" → ươ: the horn covers the whole uo cluster.
            if prev == "o" and len(out) >= 2 and out[-2] == "u":
                out[-2] = "ư"
        elif ch in TONE_MARKS and tone is None and any(c in VOWELS for c in out):
            tone = (max(i for i, c in enumerate(out) if c in VOWELS), TONE_MARKS[ch])
        elif ch.isascii() and ch.isalpha():
            out.append(ch)
        else:
            return None
    if tone is not None:
        i, mark = tone
        out[i] = out[i] + mark
    return unicodedata.normalize("NFC", "".join(out))


def telex_to_qn(code):
    parts = [telex_syllable_to_qn(s) for s in code.split()]
    return None if not parts or None in parts else " ".join(parts)


def is_valid_nom_char(c):
    """True if `c` is a valid Han/Nôm ideograph, radical, reading mark, or IVS."""
    cp = ord(c)
    if 0xE000 <= cp <= 0xF8FF or cp >= 0xF0000:
        return False
    return (
        0x4E00 <= cp <= 0x9FFF          # CJK Unified Ideographs
        or 0x3400 <= cp <= 0x4DBF       # CJK Extension A
        or 0x20000 <= cp <= 0x2A6DF     # CJK Extension B
        or 0x2A700 <= cp <= 0x2B73F     # CJK Extension C
        or 0x2B740 <= cp <= 0x2B81F     # CJK Extension D
        or 0x2B820 <= cp <= 0x2CEAF     # CJK Extension E
        or 0x2CEB0 <= cp <= 0x2EBEF     # CJK Extension F
        or 0x2EBF0 <= cp <= 0x2EE5F     # CJK Extension I
        or 0x30000 <= cp <= 0x3134F     # CJK Extension G
        or 0x31350 <= cp <= 0x323AF     # CJK Extension H
        or cp in EXT_J                  # CJK Extension J
        or 0x2E80 <= cp <= 0x2EFF       # CJK Radicals Supplement
        or 0x2F00 <= cp <= 0x2FDF       # Kangxi Radicals
        or cp == 0x3007                 # Ideographic Number Zero 〇
        or cp in COMPAT_UNIFIED         # 12 NFC-stable Unified Ideographs in Compat block
        or cp in READING_MARKS          # Vietnamese alternate reading marks (cá/nháy)
        or 0xE0100 <= cp <= 0xE01EF     # Ideographic Variation Selectors (IVS)
    )


def is_usable_text(text):
    if not text or han_count(text) == 0:
        return False
    return all(is_valid_nom_char(c) for c in text)


def han_count(text):
    """Syllable-bearing characters: variation selectors and reading marks ride on a base."""
    return sum(
        1
        for c in text
        if unicodedata.category(c) not in ("Mn", "Mc") and ord(c) not in READING_MARKS
    )


def read_rows(path):
    body = False
    with open(path, encoding="utf-8") as f:
        for line in f:
            if not body:
                body = line.startswith("...")
                continue
            if not line.strip() or line.startswith("#"):
                continue
            parts = line.rstrip("\n").split("\t")
            if len(parts) >= 3:
                yield parts[0], parts[1], int(parts[2])


def group_readings(path, verify=None):
    """text → [(reading, weight)] best first. `verify(qn) -> telex` cross-checks the
    conversion against the upstream converter; mismatching rows are dropped."""
    grouped, stats = {}, {"rows": 0, "pua_or_symbol": 0, "bad_telex": 0}
    for text, code, weight in read_rows(path):
        stats["rows"] += 1
        # Normalize CJK Compatibility Ideographs (e.g. 率/率 → 率, 直 → 直) to NFC
        # so duplicate glyphs merge their readings onto the canonical character.
        text = unicodedata.normalize("NFC", text)
        if not is_usable_text(text):
            stats["pua_or_symbol"] += 1
            continue
        qn = telex_to_qn(code)
        if qn is None or (verify and not same_telex(verify(qn), code)):
            stats["bad_telex"] += 1
            continue
        grouped.setdefault(text, {})
        grouped[text][qn] = max(weight, grouped[text].get(qn, 0))
    readings = {t: sorted(r.items(), key=lambda kv: -kv[1]) for t, r in grouped.items()}
    return readings, stats


def same_telex(a, b):
    """"ươ" is typed both "uwow" and "uow"; upstream rows use either."""
    return a.replace("uwow", "uow") == b.replace("uwow", "uow")


def rank(text, weight):
    """Freq for a Nôm Na Việt row: singles under the curated singles (>= 10000),
    compounds under the curated compound tiers (>= 3000), shorter compounds first
    so "việt nam" lists 越南 before 越南世誌."""
    n = han_count(text)
    return weight * 100 if n == 1 else 1000 + weight * 10 - 50 * (n - 2)


def merge(conn, readings, remove_tone_marks, source="nom_na_viet"):
    c = conn.cursor()
    existing = {
        ch: (rid, kw, freq, meaning)
        for rid, ch, kw, freq, meaning in c.execute(
            "SELECT id, char, keywords, freq, meaning FROM nom_data"
        )
    }
    added = enriched = 0
    for text, rs in readings.items():
        words = []
        for reading, _ in rs:
            words += [reading, remove_tone_marks(reading)]
        freq = rank(text, rs[0][1])
        if text in existing:
            # Curated rank stays, except where it sank below what Nôm Na Việt
            # attests (rank-derived curated freqs bottom out at 1: 越南).
            rid, kw, old, meaning = existing[text]
            have = set(kw.split())
            extra = [w for w in dict.fromkeys(" ".join(words).split()) if w not in have]
            # Some mined rows carry the reading without diacritics ("an com", "Lao Cai"):
            # show the marked reading instead.
            if (
                meaning != rs[0][0]
                and remove_tone_marks(rs[0][0]) == meaning.lower()
            ):
                meaning = rs[0][0]
            if extra or freq > old or meaning != existing[text][3]:
                new_kw = kw + " " + " ".join(extra) if extra else kw
                c.execute(
                    "UPDATE nom_data SET keywords = ?, freq = ?, meaning = ? WHERE id = ?",
                    (new_kw, max(freq, old), meaning, rid),
                )
                enriched += 1
            continue
        keywords = " ".join(dict.fromkeys(" ".join(words).split()))
        meta = {"u": " ".join(f"U+{ord(ch):04X}" for ch in text), "source": source}
        if len(rs) > 1:
            meta["alt"] = [r for r, _ in rs[1:]]
        c.execute(
            "INSERT INTO nom_data (char, keywords, meaning, freq, metadata) VALUES (?, ?, ?, ?, ?)",
            (text, keywords, rs[0][0], freq, json.dumps(meta, ensure_ascii=False)),
        )
        added += 1
    conn.commit()
    return added, enriched


def add_joined_keywords(conn, remove_tone_marks):
    """Compounds also match their toneless syllables typed together: "vietnam" → 越南."""
    c = conn.cursor()
    rows = c.execute("SELECT id, char, keywords, meaning FROM nom_data").fetchall()
    for rid, text, kw, meaning in rows:
        syllables = [s for s in re.split(r"[\s\-]+", meaning) if s]
        if len(syllables) < 2 or len(syllables) != han_count(text):
            continue
        joined = remove_tone_marks("".join(syllables))
        if joined.isascii() and joined.isalpha() and joined not in kw.split():
            c.execute("UPDATE nom_data SET keywords = ? WHERE id = ?", (kw + " " + joined, rid))
    conn.commit()
