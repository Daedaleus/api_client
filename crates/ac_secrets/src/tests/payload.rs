use super::*;

#[test]
fn secrets_with_the_next_format_name_are_read() {
    let values = SecretValues::from([("token".to_owned(), "abc".to_owned())]);
    let text = encode(&values);
    assert_eq!(decode(&text).unwrap(), values);
    let next = text.replace("api-client/", "cdog/");
    assert_ne!(next, text);
    assert_eq!(decode(&next).unwrap(), values);
    assert!(decode(&text.replace("/secrets", "/request")).is_err());
}
