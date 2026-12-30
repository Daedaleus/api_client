use super::*;

const NOW: i64 = 1_798_635_905_007;

fn filled(text: &str) -> Result<String, UnresolvedVariable> {
    fill(
        text,
        |name| (name == "host").then_some("localhost"),
        |value| value.value(NOW, [7; 16]),
    )
}

#[test]
fn dynamic_values_are_filled_in_beside_variables() {
    assert_eq!(
        filled("{{host}}/{{$timestamp}}/{{ $isoTimestamp }}").unwrap(),
        "localhost/1798635905/2026-12-30T13:05:05.007Z"
    );
    for name in ["$uuid", "$guid", "$randomUUID"] {
        assert_eq!(
            filled(&format!("{{{{{name}}}}}")).unwrap(),
            "07070707-0707-4707-8707-070707070707"
        );
    }
    let number: u32 = filled("{{$randomInt}}").unwrap().parse().unwrap();
    assert!(number <= 1_000);
    assert_eq!(
        filled("{{$randomColor}}").unwrap_err(),
        UnresolvedVariable("$randomColor".into())
    );
}

#[test]
fn a_variable_of_the_same_name_wins() {
    let own = fill("{{$uuid}}", |_| Some("mine"), |_| unreachable!());
    assert_eq!(own.unwrap(), "mine");
}

#[test]
fn times_before_1970_have_a_date_too() {
    assert_eq!(
        DynamicValue::IsoTimestamp.value(-1, [0; 16]),
        "1969-12-31T23:59:59.999Z"
    );
}
