use std::time::Duration;

use instant::Instant;

use warpui::EntityId;

use super::{CONFIRM_WINDOW, PasteDecision, PasteGuard, line_break_count};

fn is_held(decision: &PasteDecision) -> bool {
    matches!(decision, PasteDecision::HoldBack(_))
}

#[test]
fn a_paste_with_no_line_break_goes_through() {
    let mut guard = PasteGuard::default();
    let decision = guard.check(EntityId::new(), "ls -la", false, Instant::now());
    assert_eq!(decision, PasteDecision::Send);
}

#[test]
fn bracketed_paste_is_never_held() {
    let mut guard = PasteGuard::default();
    let decision = guard.check(EntityId::new(), "rm a\nrm b\n", true, Instant::now());
    assert_eq!(decision, PasteDecision::Send);
}

#[test]
fn a_paste_of_only_line_breaks_goes_through() {
    let mut guard = PasteGuard::default();
    let decision = guard.check(EntityId::new(), "\n\r\n", false, Instant::now());
    assert_eq!(decision, PasteDecision::Send);
}

#[test]
fn a_multi_line_paste_is_held_then_sent_the_second_time() {
    let mut guard = PasteGuard::default();
    let view = EntityId::new();
    let now = Instant::now();

    let first = guard.check(view, "rm a\nrm b", false, now);
    let PasteDecision::HoldBack(text) = first else {
        panic!("the first paste must be held, got {first:?}");
    };
    assert!(text.contains("1 line break,"), "got: {text}");

    let second = guard.check(view, "rm a\nrm b", false, now + Duration::from_secs(2));
    assert_eq!(second, PasteDecision::Send);

    // The confirm is used up, so a third paste is held again.
    let third = guard.check(view, "rm a\nrm b", false, now + Duration::from_secs(3));
    assert!(is_held(&third));
}

#[test]
fn a_single_line_with_a_trailing_line_break_is_held() {
    let mut guard = PasteGuard::default();
    let decision = guard.check(EntityId::new(), "make deploy\n", false, Instant::now());
    assert!(is_held(&decision));
}

#[test]
fn the_confirm_ends_after_the_window() {
    let mut guard = PasteGuard::default();
    let view = EntityId::new();
    let now = Instant::now();

    assert!(is_held(&guard.check(view, "a\nb", false, now)));
    let late = now + CONFIRM_WINDOW + Duration::from_secs(1);
    assert!(is_held(&guard.check(view, "a\nb", false, late)));
}

#[test]
fn other_text_or_another_view_needs_its_own_confirm() {
    let mut guard = PasteGuard::default();
    let view = EntityId::new();
    let now = Instant::now();

    assert!(is_held(&guard.check(view, "a\nb", false, now)));
    assert!(is_held(&guard.check(view, "a\nc", false, now)));
    assert!(is_held(&guard.check(EntityId::new(), "a\nc", false, now)));
}

#[test]
fn line_breaks_count_crlf_as_one() {
    assert_eq!(line_break_count("a\r\nb\rc\nd"), 3);
    assert_eq!(line_break_count("one line"), 0);
}

#[test]
fn the_warning_gives_the_count_and_the_window() {
    let mut guard = PasteGuard::default();
    let decision = guard.check(EntityId::new(), "a\nb\nc\n", false, Instant::now());
    let PasteDecision::HoldBack(text) = decision else {
        panic!("must be held");
    };
    assert!(text.contains("3 line breaks"), "got: {text}");
    assert!(text.contains("8 seconds"), "got: {text}");
}
