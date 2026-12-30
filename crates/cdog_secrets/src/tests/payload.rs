use super::*;

#[test]
fn secrets_from_before_the_rename_are_still_read() {
    let values = SecretValues::from([("token".to_owned(), "abc".to_owned())]);
    let text = encode(&values);
    assert_eq!(decode(&text).unwrap(), values);
    let old = text.replace("cdog/", "api-client/");
    assert_ne!(old, text);
    assert_eq!(decode(&old).unwrap(), values);
    assert!(decode(&text.replace("cdog/secrets", "cdog/request")).is_err());
}
