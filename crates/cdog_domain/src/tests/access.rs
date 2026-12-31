use super::*;

fn status(environment: ItemId, status: u16) -> ExpectedStatus {
    ExpectedStatus {
        environment,
        name: "DEV/User".into(),
        status,
    }
}

#[test]
fn a_status_replaces_the_earlier_one_of_the_same_role() {
    let (list, user, guest) = (ItemId::new(), ItemId::new(), ItemId::new());
    let mut expected = ExpectedAccess::default();
    assert!(expected.is_empty());
    expected.expect(list, "List", status(user, 200));
    expected.expect(list, "List", status(guest, 403));
    expected.expect(list, "Orders/List", status(user, 204));
    assert_eq!(expected.status(list, user), Some(204));
    assert_eq!(expected.status(list, guest), Some(403));
    assert_eq!(expected.status(guest, guest), None);
    assert_eq!(expected.requests.len(), 1);
    assert_eq!(expected.requests[0].name, "Orders/List");
}

#[test]
fn what_nothing_is_expected_of_goes() {
    let (list, user) = (ItemId::new(), ItemId::new());
    let mut expected = ExpectedAccess::default();
    expected.expect(list, "List", status(user, 200));
    expected.forget(list, user);
    assert_eq!(expected.status(list, user), None);
    expected.tidy();
    assert!(expected.is_empty());
}
