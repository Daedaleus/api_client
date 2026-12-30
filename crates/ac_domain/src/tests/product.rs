use super::*;

#[test]
fn formats_are_known_by_their_current_and_next_name() {
    assert!(is_format("api-client/request", "api-client/request"));
    assert!(is_format("cdog/request", "api-client/request"));
    for other in ["cdog/folder", "api-client/folder", "request", ""] {
        assert!(!is_format(other, "api-client/request"), "{other}");
    }
}
