use super::*;
use crate::command::{Command, Query};
use crate::test_support::{Fixture, changed};
use crate::text::keys;

#[tokio::test]
async fn flows_are_created_read_saved_and_deleted() {
    let fixture = Fixture::new();
    let collection_id = || fixture.collection.clone();
    let read = |name: &str| {
        fixture.app.query(Query::Flow {
            collection_id: collection_id(),
            name: name.into(),
        })
    };
    assert_eq!(fixture.tree().flows, [] as [String; 0]);
    let (tree, created) = changed(fixture.run(Command::CreateFlow {
        collection_id: collection_id(),
        name: "order".into(),
        source: "first".into(),
    }));
    assert_eq!(tree.flows, ["order"]);
    assert_eq!(created.as_deref(), Some("order"));
    let ack = fixture.run(Command::SaveFlow {
        collection_id: collection_id(),
        name: "order".into(),
        source: "second".into(),
    });
    assert_eq!(ack, CommandAck::FlowSaved);
    assert_eq!(
        read("order").unwrap(),
        QueryResult::Flow {
            source: "second".into()
        }
    );

    // A name is no path: only the collection's flows can be reached.
    let error = read("../collection").unwrap_err();
    assert_eq!(error.user_text().key, keys::UNKNOWN_FLOW);
    let error = fixture.fail(Command::SaveFlow {
        collection_id: collection_id(),
        name: "other".into(),
        source: String::new(),
    });
    assert_eq!(error.user_text().key, keys::UNKNOWN_FLOW);

    let (tree, _) = changed(fixture.run(Command::DeleteFlow {
        collection_id: collection_id(),
        name: "order".into(),
    }));
    assert_eq!(tree.flows, [] as [String; 0]);
}
