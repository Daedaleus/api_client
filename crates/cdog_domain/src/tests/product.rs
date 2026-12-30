use super::*;

#[test]
fn formats_are_known_by_their_current_and_former_name() {
    assert!(is_format("cdog/request", "cdog/request"));
    assert!(is_format("api-client/request", "cdog/request"));
    for other in ["cdog/folder", "api-client/folder", "request", ""] {
        assert!(!is_format(other, "cdog/request"), "{other}");
    }
}
