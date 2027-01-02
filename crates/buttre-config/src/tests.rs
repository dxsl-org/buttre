//! The window's contract with `run()`, driven headless by keyboard (focus
//! order, not pixel positions, so layout changes do not break them). The
//! stores are not touched: callbacks are recorded instead.

use std::cell::RefCell;
use std::rc::Rc;

use lipos::prelude::*;
use lipos::testing::Harness;

use super::generated::{ConfigWindow, MacroRow};

const SIZE: (u32, u32) = (600, 420);

fn counter() -> (Rc<RefCell<u32>>, impl Fn() + 'static) {
    let n = Rc::new(RefCell::new(0));
    let m = Rc::clone(&n);
    (n, move || *m.borrow_mut() += 1)
}

fn tab(h: &mut Harness, times: usize) {
    for _ in 0..times {
        h.press(KeyCode::Tab);
    }
}

#[test]
fn a_user_toggle_saves_once_and_a_programmatic_set_never_saves() {
    let window = ConfigWindow::new();
    let (saves, on_save) = counter();
    window.on_save_settings(on_save);
    let mut h = Harness::new(window.clone(), SIZE);

    // The 1 s poll writes widgets from disk: no save may follow.
    window.strict_spelling.set(true);
    window.autostart.set(true);
    h.frame();
    assert_eq!(*saves.borrow(), 0, "programmatic sets do not save");

    // Focus order: the tab titles, then the first checkbox (autostart).
    tab(&mut h, 2);
    h.press(KeyCode::Enter);
    assert!(
        !window.autostart.value(),
        "Enter toggled the focused checkbox"
    );
    assert_eq!(*saves.borrow(), 1, "one user change, one save");
}

#[test]
fn hidden_checkboxes_are_skipped() {
    let window = ConfigWindow::new();
    window.show_autostart.set(false);
    let mut h = Harness::new(window.clone(), SIZE);
    tab(&mut h, 2);
    h.press(KeyCode::Enter);
    assert!(
        window.raw_backspace.value(),
        "the first checkbox is raw backspace now"
    );
}

#[test]
fn the_macro_form_clears_only_when_the_save_succeeds() {
    let window = ConfigWindow::new();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let accept = Rc::new(RefCell::new(true));
    let (seen, ok) = (Rc::clone(&calls), Rc::clone(&accept));
    window.on_save_macro(move |old, trigger, expand, enabled| {
        seen.borrow_mut().push((old, trigger, expand, enabled));
        *ok.borrow()
    });
    window.tab.set(2);
    let mut h = Harness::new(window.clone(), SIZE);

    // No rows: titles, "Bật chức năng gõ tắt", "Mở tệp gốc", trigger field,
    // expansion field, "Bật", "Thêm".
    tab(&mut h, 4);
    h.type_text("vn");
    tab(&mut h, 1);
    h.type_text("Việt Nam");
    tab(&mut h, 2);
    *accept.borrow_mut() = false;
    h.press(KeyCode::Enter);
    h.press(KeyCode::Enter);
    *accept.borrow_mut() = true;
    h.press(KeyCode::Enter);
    h.press(KeyCode::Enter);
    let add = (
        String::new(),
        "vn".to_string(),
        "Việt Nam".to_string(),
        true,
    );
    let cleared = (String::new(), String::new(), String::new(), true);
    assert_eq!(
        *calls.borrow(),
        [add.clone(), add.clone(), add, cleared],
        "a refused save keeps the form; an accepted one clears it"
    );
}

#[test]
fn editing_a_row_fills_the_form_with_it() {
    let window = ConfigWindow::new();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&calls);
    window.on_save_macro(move |old, trigger, expand, enabled| {
        seen.borrow_mut().push((old, trigger, expand, enabled));
        true
    });
    window.macro_rows.set(ModelRc::from(vec![MacroRow {
        trigger: "hn".into(),
        expand: "Hà Nội".into(),
        enabled: false,
    }]));
    window.tab.set(2);
    let mut h = Harness::new(window.clone(), SIZE);
    // Titles, "Bật chức năng gõ tắt", "Mở tệp gốc", then the row's "Sửa".
    tab(&mut h, 4);
    h.press(KeyCode::Enter);
    // "Sửa", "×", trigger, expansion, "Bật", "Lưu".
    tab(&mut h, 5);
    h.press(KeyCode::Enter);
    assert_eq!(
        *calls.borrow(),
        [(
            "hn".to_string(),
            "hn".to_string(),
            "Hà Nội".to_string(),
            false
        )]
    );
}

#[test]
fn macro_tab_header_toggles_shorthand_and_opens_macros_file() {
    let window = ConfigWindow::new();
    let (saves, on_save) = counter();
    let (opens, on_open) = counter();
    window.on_save_settings(on_save);
    window.on_open_macros_file(on_open);
    window.tab.set(2);
    let mut h = Harness::new(window.clone(), SIZE);

    assert!(window.shorthand_enabled.value());
    // Titles, then "Bật chức năng gõ tắt".
    tab(&mut h, 2);
    h.press(KeyCode::Enter);
    assert!(
        !window.shorthand_enabled.value(),
        "Enter toggled the master shorthand checkbox on the Gõ tắt tab"
    );
    assert_eq!(*saves.borrow(), 1);

    // Next focusable control: "Mở tệp gốc".
    tab(&mut h, 1);
    h.press(KeyCode::Enter);
    assert_eq!(*opens.borrow(), 1);
}

#[test]
fn saving_enabled_macro_auto_enables_shorthand_only_when_needed() {
    let shorthand = Signal::new(false);
    assert!(
        !super::auto_enable_shorthand_on_macro_save(&shorthand, false),
        "saving a disabled macro must not flip global shorthand on"
    );
    assert!(!shorthand.value());

    assert!(
        super::auto_enable_shorthand_on_macro_save(&shorthand, true),
        "saving an enabled macro while global shorthand is off must flip it on"
    );
    assert!(shorthand.value());

    assert!(
        !super::auto_enable_shorthand_on_macro_save(&shorthand, true),
        "already-enabled global shorthand needs no extra save"
    );
    assert!(shorthand.value());
}

#[test]
fn close_asks_once_and_saves_nothing() {
    let window = ConfigWindow::new();
    let (closes, on_close) = counter();
    let (saves, on_save) = counter();
    window.on_close_window(on_close);
    window.on_save_settings(on_save);
    let mut h = Harness::new(window.clone(), SIZE);
    // Backwards from nothing focused: the last control, "Đóng".
    h.press_with(KeyCode::Tab, Modifiers::new(true, false, false, false));
    h.press(KeyCode::Enter);
    assert_eq!((*closes.borrow(), *saves.borrow()), (1, 0));
}
