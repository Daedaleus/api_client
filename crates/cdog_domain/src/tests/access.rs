use super::*;

fn status(environment: ItemId, status: u16) -> ExpectedStatus {
    ExpectedStatus {
        environment,
        name: "DEV/Customer".into(),
        status,
    }
}

#[test]
fn a_status_replaces_the_earlier_one_of_the_same_role() {
    let (list, customer, guest) = (ItemId::new(), ItemId::new(), ItemId::new());
    let mut expected = ExpectedAccess::default();
    assert!(expected.is_empty());
    expected.expect(list, "List", status(customer, 200));
    expected.expect(list, "List", status(guest, 403));
    expected.expect(list, "Orders/List", status(customer, 204));
    assert_eq!(expected.status(list, customer), Some(204));
    assert_eq!(expected.status(list, guest), Some(403));
    assert_eq!(expected.status(guest, guest), None);
    assert_eq!(expected.requests.len(), 1);
    assert_eq!(expected.requests[0].name, "Orders/List");
}

#[test]
fn what_nothing_is_expected_of_goes() {
    let (list, customer) = (ItemId::new(), ItemId::new());
    let mut expected = ExpectedAccess::default();
    expected.expect(list, "List", status(customer, 200));
    expected.forget(list, customer);
    assert_eq!(expected.status(list, customer), None);
    expected.tidy();
    assert!(expected.is_empty());
}
