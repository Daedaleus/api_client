use super::*;

#[test]
fn formats_are_known_by_their_current_and_next_name() {
    assert!(is_format("cdog/request", "cdog/request"));
    assert!(is_format("cdog/request", "cdog/request"));
    for other in ["cdog/folder", "cdog/folder", "request", ""] {
        assert!(!is_format(other, "cdog/request"), "{other}");
    }
}
