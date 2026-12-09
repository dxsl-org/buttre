//! Simple candidate window for Hook mode
//!
//! Displays a list of numbered candidates (1-5) using a simple Win32 window.

use buttre_engine::pipeline::Candidate;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static WINDOW_HANDLE: AtomicIsize = AtomicIsize::new(0);
static CANDIDATES: OnceLock<std::sync::Mutex<Vec<Candidate>>> = OnceLock::new();
static INPUT_TEXT: OnceLock<std::sync::Mutex<String>> = OnceLock::new();
static CANDIDATES_TEXT: OnceLock<std::sync::Mutex<String>> = OnceLock::new(); // Lưu text đã hiển thị
static IS_SHOWING: AtomicBool = AtomicBool::new(false);

const WINDOW_CLASS: &str = "buttreCandidateWindow";

/// Initialize candidate window (call once at startup)
pub fn init() -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        // Register window class
        let class_name = WINDOW_CLASS
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>();

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: HINSTANCE::default(),
            hIcon: HICON::default(),
            hCursor: LoadCursorW(None, IDC_ARROW).ok().unwrap_or_default(),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as _),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hIconSm: HICON::default(),
        };

        if RegisterClassExW(&wc) == 0 {
            let err = std::io::Error::last_os_error();
            tracing::warn!("Failed to register candidate window class: {}", err);
        }

        // Create hidden window
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(class_name.as_ptr()),
            windows::core::w!("buttre Candidates"),
            WS_POPUP | WS_BORDER,
            0,
            0,
            300,
            200,
            None,
            None,
            None,
            None,
        )
        .unwrap_or_default();

        if !hwnd.is_invalid() {
            WINDOW_HANDLE.store(hwnd.0 as isize, Ordering::Release);
        }
    }

    CANDIDATES.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    INPUT_TEXT.get_or_init(|| std::sync::Mutex::new(String::new()));
    CANDIDATES_TEXT.get_or_init(|| std::sync::Mutex::new(String::new()));
    Ok(())
}

/// Window procedure for candidate window
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            // SAFETY: BeginPaint is safe to call with valid HWND
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };

            // Draw candidates
            if let Some(cand_lock) = CANDIDATES.get() {
                if let Ok(cands) = cand_lock.lock() {
                    let mut y = 10;
                    for (i, candidate) in cands.iter().take(5).enumerate() {
                        let text = format!("{}. {}", i + 1, candidate.text);
                        let mut text_wide: Vec<u16> =
                            text.encode_utf16().chain(std::iter::once(0)).collect();

                        let mut rect = RECT {
                            left: 10,
                            top: y,
                            right: 290,
                            bottom: y + 30,
                        };

                        // SAFETY: DrawTextW is safe to call with valid HDC
                        unsafe {
                            DrawTextW(
                                hdc,
                                &mut text_wide,
                                &mut rect,
                                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                            );
                        }

                        y += 35;
                    }
                }
            }

            // SAFETY: EndPaint is safe to call with valid HWND
            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        // SAFETY: DefWindowProcW is safe to call with valid parameters
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Show candidates inline (returns formatted text to display)
/// Format: " 1天 2𡗶 trời 3霄 4𡗶 5天"
pub fn show_candidates(candidates: Vec<Candidate>, input: String) -> Option<String> {
    if candidates.is_empty() {
        return None;
    }

    // Store candidates (full Candidate objects with display text and value)
    if let Some(cand_lock) = CANDIDATES.get() {
        if let Ok(mut cands) = cand_lock.lock() {
            *cands = candidates.clone();
        }
    }

    // Store input text (để biết cần xóa bao nhiêu ký tự)
    if let Some(input_lock) = INPUT_TEXT.get() {
        if let Ok(mut input_text) = input_lock.lock() {
            *input_text = input.clone();
        }
    }

    // Format candidates: " 1𡗶 trời 2天 3霄"
    // Display includes the Vietnamese meaning, minus the parentheses the
    // engine's display text carries (see `inline_label`).
    // Note: main_action already committed/replaced the input text,
    // so we only need to append candidates
    // Add leading space for better readability: "tr 1𡨸 2𡧲 3𡷿"
    let mut formatted = String::from(" "); // Leading space
    for (i, candidate) in candidates.iter().take(5).enumerate() {
        if i > 0 {
            formatted.push(' ');
        }
        formatted.push_str(&format!("{}{}", i + 1, inline_label(candidate)));
    }

    // Store formatted text for later deletion
    if let Some(text_lock) = CANDIDATES_TEXT.get() {
        if let Ok(mut text) = text_lock.lock() {
            *text = formatted.clone();
        }
    }

    IS_SHOWING.store(true, Ordering::Release);

    tracing::info!(
        "Showing {} candidates inline: {}",
        candidates.len(),
        formatted
    );
    Some(formatted)
}

/// Inline label of one candidate: the engine's display text `𡗶 (trời)` as
/// `𡗶 trời`.
///
/// Every inline character is typed into the user's document and deleted
/// again on the next keystroke; in Windows 11 Notepad each one costs
/// milliseconds (measured: ~210 → ~150 ms per keystroke for a 5-candidate
/// line without the parentheses). The numbered prefix already separates
/// candidates, so the parentheses carry no information. Text that is not
/// in `value (meaning)` form is shown unchanged.
fn inline_label(candidate: &Candidate) -> std::borrow::Cow<'_, str> {
    let meaning = candidate.value.as_deref().and_then(|value| {
        let meaning = candidate
            .text
            .strip_prefix(value)?
            .trim_start()
            .strip_prefix('(')?
            .strip_suffix(')')?;
        Some((value, meaning))
    });
    match meaning {
        Some((value, meaning)) => format!("{value} {meaning}").into(),
        None => candidate.text.as_str().into(),
    }
}

/// Hide candidates (clear inline state)
pub fn hide_candidates() {
    IS_SHOWING.store(false, Ordering::Release);

    if let Some(cand_lock) = CANDIDATES.get() {
        if let Ok(mut cands) = cand_lock.lock() {
            cands.clear();
        }
    }

    if let Some(input_lock) = INPUT_TEXT.get() {
        if let Ok(mut input_text) = input_lock.lock() {
            input_text.clear();
        }
    }

    if let Some(text_lock) = CANDIDATES_TEXT.get() {
        if let Ok(mut text) = text_lock.lock() {
            text.clear();
        }
    }

    tracing::debug!("Candidates hidden");
}

/// Check if candidates are showing
pub fn is_showing() -> bool {
    IS_SHOWING.load(Ordering::Acquire)
}

/// Show next-word suggestions inline right after a committed candidate:
/// [`show_candidates`] with nothing typed in front of the list, so
/// [`select_candidate`] deletes only the list itself.
pub fn show_suggestions(candidates: Vec<Candidate>) -> Option<String> {
    show_candidates(candidates, String::new())
}

/// Is the inline list next-word suggestions (no typed reading before it)?
/// A lookup list always follows the syllable it was looked up for.
pub fn is_suggesting() -> bool {
    is_showing() && get_input_text_len() == 0
}

/// Get length of currently displayed candidates text (for deletion)
pub fn get_candidates_text_len() -> usize {
    if let Some(text_lock) = CANDIDATES_TEXT.get() {
        if let Ok(text) = text_lock.lock() {
            text.chars().count()
        } else {
            0
        }
    } else {
        0
    }
}

/// Get input text length (for backspace calculation)
pub fn get_input_text_len() -> usize {
    if let Some(input_lock) = INPUT_TEXT.get() {
        if let Ok(input) = input_lock.lock() {
            input.chars().count()
        } else {
            0
        }
    } else {
        0
    }
}

/// Get the number of currently displayed candidates
pub fn get_candidates_count() -> usize {
    if let Some(cand_lock) = CANDIDATES.get() {
        if let Ok(cands) = cand_lock.lock() {
            cands.len()
        } else {
            0
        }
    } else {
        0
    }
}

/// Get candidate by index (0-based)
/// Returns the Candidate object if found
pub fn get_candidate(index: usize) -> Option<Candidate> {
    if let Some(cand_lock) = CANDIDATES.get() {
        if let Ok(cands) = cand_lock.lock() {
            cands.get(index).cloned()
        } else {
            None
        }
    } else {
        None
    }
}

/// Select candidate by number (1-5)
/// Returns (selected_value, backspace_count) if valid
/// selected_value is the actual Nôm character (without Vietnamese meaning in parentheses)
/// backspace_count = input_text.len() + candidates_text.len()
pub fn select_candidate(number: u8) -> Option<(String, usize)> {
    if !(1..=5).contains(&number) {
        return None;
    }

    let index = (number - 1) as usize;
    let candidate = get_candidate(index)?;

    // Extract the actual value to insert (just the Nôm character, not the display text)
    let selected_value = candidate.get_value().to_string();

    // Calculate total backspace count:
    // 1. Input text (e.g., "troi")
    // 2. Candidates text (e.g., " 1𡗶 trời 2天 3霄")
    let input_len = if let Some(input_lock) = INPUT_TEXT.get() {
        if let Ok(input_text) = input_lock.lock() {
            input_text.chars().count()
        } else {
            0
        }
    } else {
        0
    };

    let candidates_len = if let Some(text_lock) = CANDIDATES_TEXT.get() {
        if let Ok(text) = text_lock.lock() {
            text.chars().count()
        } else {
            0
        }
    } else {
        0
    };

    let backspace_count = input_len + candidates_len;

    hide_candidates();
    Some((selected_value, backspace_count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use buttre_engine::pipeline::CandidateType;

    fn candidate(text: &str, value: Option<&str>) -> Candidate {
        Candidate {
            text: text.to_string(),
            value: value.map(str::to_string),
            candidate_type: CandidateType::Nom,
            score: 0.0,
        }
    }

    #[test]
    fn inline_label_drops_parentheses_around_meaning() {
        assert_eq!(inline_label(&candidate("𡗶 (trời)", Some("𡗶"))), "𡗶 trời");
    }

    /// Meanings that contain parentheses themselves keep their inner ones.
    #[test]
    fn inline_label_keeps_inner_parentheses() {
        assert_eq!(
            inline_label(&candidate("天 (trời (cõi))", Some("天"))),
            "天 trời (cõi)"
        );
    }

    #[test]
    fn inline_label_leaves_other_shapes_unchanged() {
        assert_eq!(inline_label(&candidate("天", None)), "天");
        assert_eq!(inline_label(&candidate("天 trời", Some("天"))), "天 trời");
    }
}
