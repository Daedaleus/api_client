use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde_json::Value;

use super::*;

/// Shared with the tests of `values.ts`, which does the same in TypeScript.
const CASES: &str = include_str!("fixtures/dynamic-values.json");

fn cases() -> (Value, ZonedDateTime) {
    let cases: Value = serde_json::from_str(CASES).unwrap();
    let now = Timestamp::from_millisecond(cases["now"].as_i64().unwrap()).unwrap();
    let zone = TimeZone::get(cases["zone"].as_str().unwrap()).unwrap();
    let now = now.to_zoned_datetime(zone);
    (cases, now)
}

fn made(name: &str) -> Option<String> {
    let (_, now) = cases();
    DynamicValue::named(name)?.value(&now, |bytes| bytes.fill(7))
}

#[test]
fn moments_are_shifted_written_and_seen_from_a_time_zone() {
    let (cases, _) = cases();
    for (name, expected) in cases["values"].as_object().unwrap() {
        assert_eq!(made(name).as_deref(), expected.as_str(), "{name}");
    }
    for name in cases["unknown"].as_array().unwrap() {
        assert_eq!(made(name.as_str().unwrap()), None, "{name}");
    }
}

#[test]
fn random_values_have_the_wanted_form() {
    for name in ["$uuid", "$guid", "$randomUUID"] {
        assert_eq!(made(name).unwrap(), "07070707-0707-4707-8707-070707070707");
    }
    let number = |name| made(name).unwrap().parse::<i64>().unwrap();
    assert!((0..=1_000).contains(&number("$randomInt")));
    assert!((-3..=-1).contains(&number("$randomInt -3 -1")));
    assert_eq!(number("$randomInt 5 5"), 5);
    assert_eq!(made("$randomString").unwrap(), "h".repeat(16));
    assert_eq!(made("$randomString 3").unwrap(), "hhh");
    assert_eq!(made("$randomEmail").unwrap(), "user-hhhhhhhhhh@example.com");
}

#[test]
fn dynamic_values_are_filled_in_beside_variables() {
    let (_, now) = cases();
    let filled = |text: &str| {
        fill(
            text,
            |name| (name == "host").then_some("localhost"),
            |value| value.value(&now, |bytes| bytes.fill(7)),
        )
    };
    assert_eq!(
        filled("{{host}}/{{ $today +1d }}?at={{$now utc 'HH:mm'}}").unwrap(),
        "localhost/2026-12-31?at=13:05"
    );
    // Neither known nor in range.
    for name in ["$randomColor", "$now +9999y"] {
        assert_eq!(
            filled(&format!("{{{{{name}}}}}")).unwrap_err(),
            UnresolvedVariable(name.into())
        );
    }
}

#[test]
fn a_variable_of_the_same_name_wins() {
    let own = fill("{{$uuid}}", |_| Some("mine"), |_| unreachable!());
    assert_eq!(own.unwrap(), "mine");
}
