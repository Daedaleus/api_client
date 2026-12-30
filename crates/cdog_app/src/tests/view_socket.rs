use super::*;

#[test]
fn long_texts_are_cut_between_characters() {
    let short = SocketMessageView::text("grün", true);
    assert_eq!((short.text.as_str(), short.size_bytes), ("grün", 5));
    assert!(short.sent && !short.truncated);

    let long = SocketMessageView::text(&"ü".repeat(SHOWN_CHARS + 1), false);
    assert_eq!(long.text.chars().count(), SHOWN_CHARS);
    assert!(long.truncated);
    assert_eq!(long.size_bytes, 200_002);
}
