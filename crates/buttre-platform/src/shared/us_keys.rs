//! Physical key → US-layout key name, per platform key-code space.
//!
//! AltGr layers in keyboard TOMLs (`[transformations_altgr]`) are named by
//! the US-layout key (`"k"`, `"1"`, `";"`). With AltGr held, the keysym or
//! character a host receives depends on the user's OS layout (US: Alt+k;
//! a layout with ISO_Level3_Shift: some level-3 symbol), so hosts resolve the
//! key from its physical code instead. Only the printable main block is
//! covered — the keys a layer can name.

/// Linux evdev key code (`KEY_*`, as delivered by Wayland and IBus; X11
/// keycodes are these + 8) → US key.
pub fn evdev_us_key(code: u32) -> Option<char> {
    const ROW1: &str = "1234567890-="; // KEY_1 = 2 … KEY_EQUAL = 13
    const ROW2: &str = "qwertyuiop[]"; // KEY_Q = 16 … KEY_RIGHTBRACE = 27
    const ROW3: &str = "asdfghjkl;'`"; // KEY_A = 30 … KEY_GRAVE = 41
    const ROW4: &str = "\\zxcvbnm,./"; // KEY_BACKSLASH = 43 … KEY_SLASH = 53
    let nth = |row: &str, i: u32| row.chars().nth(i as usize);
    match code {
        2..=13 => nth(ROW1, code - 2),
        16..=27 => nth(ROW2, code - 16),
        30..=41 => nth(ROW3, code - 30),
        43..=53 => nth(ROW4, code - 43),
        _ => None,
    }
}

/// Windows virtual-key code → US key. VK codes for letters and digits are
/// layout-independent; the `VK_OEM_*` punctuation codes follow the US layout.
pub fn vk_us_key(vk: u16) -> Option<char> {
    match vk {
        0x30..=0x39 => char::from_u32(u32::from(vk)),
        0x41..=0x5A => char::from_u32(u32::from(vk) + 0x20),
        0xBA => Some(';'),
        0xBB => Some('='),
        0xBC => Some(','),
        0xBD => Some('-'),
        0xBE => Some('.'),
        0xBF => Some('/'),
        0xC0 => Some('`'),
        0xDB => Some('['),
        0xDC => Some('\\'),
        0xDD => Some(']'),
        0xDE => Some('\''),
        _ => None,
    }
}

/// macOS virtual key code (`kVK_ANSI_*`, ANSI layout positions) → US key.
pub fn mac_us_key(keycode: u16) -> Option<char> {
    // Index = kVK_ANSI_* code; '\0' marks codes that are not printable keys.
    const TABLE: &[u8] = b"asdfhgzxcv\0bqweryt123465=97-80]ou[ip\0lj'k;\\,/nm.";
    match keycode {
        0x32 => Some('`'),
        _ => TABLE
            .get(usize::from(keycode))
            .filter(|&&b| b != 0)
            .map(|&b| char::from(b)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evdev_main_block() {
        assert_eq!(evdev_us_key(2), Some('1'));
        assert_eq!(evdev_us_key(13), Some('='));
        assert_eq!(evdev_us_key(16), Some('q'));
        assert_eq!(evdev_us_key(37), Some('k'));
        assert_eq!(evdev_us_key(39), Some(';'));
        assert_eq!(evdev_us_key(41), Some('`'));
        assert_eq!(evdev_us_key(43), Some('\\'));
        assert_eq!(evdev_us_key(52), Some('.'));
        assert_eq!(evdev_us_key(57), None); // space
        assert_eq!(evdev_us_key(100), None); // right alt
    }

    #[test]
    fn vk_main_block() {
        assert_eq!(vk_us_key(0x4B), Some('k'));
        assert_eq!(vk_us_key(0x31), Some('1'));
        assert_eq!(vk_us_key(0xBA), Some(';'));
        assert_eq!(vk_us_key(0xDE), Some('\''));
        assert_eq!(vk_us_key(0x20), None);
    }

    #[test]
    fn mac_ansi_positions() {
        assert_eq!(mac_us_key(0x00), Some('a'));
        assert_eq!(mac_us_key(0x0A), None);
        assert_eq!(mac_us_key(0x0B), Some('b'));
        assert_eq!(mac_us_key(0x12), Some('1'));
        assert_eq!(mac_us_key(0x16), Some('6'));
        assert_eq!(mac_us_key(0x17), Some('5'));
        assert_eq!(mac_us_key(0x1E), Some(']'));
        assert_eq!(mac_us_key(0x24), None); // return
        assert_eq!(mac_us_key(0x28), Some('k'));
        assert_eq!(mac_us_key(0x29), Some(';'));
        assert_eq!(mac_us_key(0x2A), Some('\\'));
        assert_eq!(mac_us_key(0x2F), Some('.'));
        assert_eq!(mac_us_key(0x32), Some('`'));
    }
}
