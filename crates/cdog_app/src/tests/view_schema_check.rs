use super::*;

fn finding(kind: FindingKind) -> Finding {
    Finding {
        place: "$.a".into(),
        count: 1,
        kind,
    }
}

#[test]
fn every_finding_has_a_text() {
    let kinds = [
        FindingKind::UndocumentedStatus(500),
        FindingKind::NoBody,
        FindingKind::NotJson,
        FindingKind::Missing,
        FindingKind::WrongType {
            expected: "string".into(),
            found: "null",
        },
        FindingKind::NotAllowed("1".into()),
        FindingKind::Forbidden,
        FindingKind::Undocumented,
    ];
    let mut texts: Vec<_> = kinds.iter().map(|kind| text_of(kind).key).collect();
    texts.sort_unstable();
    texts.dedup();
    assert_eq!(texts.len(), kinds.len());
}

#[test]
fn only_the_first_findings_are_listed() {
    let check = Ok(vec![finding(FindingKind::Undocumented); MAX_FINDINGS + 3]);
    let view = SchemaCheckView::new(&check);
    assert_eq!((view.findings.len(), view.more), (MAX_FINDINGS, 3));
    assert!(as_test(&check).passed);
}

#[test]
fn a_damaged_description_is_reported() {
    let check = Err(UserText::new(keys::SCHEMA_NOT_JSON).with("path", ".schema.json"));
    assert!(SchemaCheckView::new(&check).error.is_some());
    let test = as_test(&check);
    assert!(!test.passed);
    assert_eq!(test.message.as_deref(), Some(".schema.json"));
}
