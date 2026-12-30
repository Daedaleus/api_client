use cdog_domain::collection::{Item, Request};

use crate::command::{Command, CommandAck, Query, QueryResult};
use crate::error::AppError;
use crate::test_support::Fixture;
use crate::testing::{FakeHttpSender, response};
use crate::text::keys;
use crate::view::{CollectionView, SourceFieldView, TakenFieldView, UpdateKindView};

const URL: &str = "https://bob:pw@shop.example/openapi.json?group=v1#top";

fn description(paths: &str) -> String {
    format!(
        r#"{{"openapi": "3.0.4", "info": {{"title": "Pets"}},
        "servers": [{{"url": "/api"}}], "paths": {{{paths}}}}}"#
    )
}

const LIST: &str = r#""/pets": {"get": {"summary": "List", "tags": ["pets"]}}"#;
const LIST_V2: &str = r#""/pets": {"get": {"summary": "List", "tags": ["pets"],
    "description": "All pets."}},
    "/pets/{id}": {"get": {"summary": "One", "tags": ["pets"]}},
    "/cats": {"get": {"summary": "Cats", "tags": ["cats"]}},
    "/cats/{id}": {"get": {"summary": "Cat", "tags": ["cats"]}}"#;

fn imported(ack: CommandAck) -> Box<CollectionView> {
    match ack {
        CommandAck::CollectionImported { collection, .. } => collection,
        other => panic!("expected an import: {other:?}"),
    }
}

/// What an update would do, e.g. `Changed(Docs) List`.
fn checked(ack: CommandAck) -> Vec<String> {
    match ack {
        CommandAck::UpdateChecked { notes } => notes
            .iter()
            .map(|note| match note.field {
                Some(field) => format!("{:?}({field:?}) {}", note.kind, note.item),
                None => format!("{:?} {}", note.kind, note.item),
            })
            .collect(),
        other => panic!("expected a comparison: {other:?}"),
    }
}

/// Carries out the checked update.
fn apply(fixture: &Fixture, id: &str, taken: Vec<TakenFieldView>) -> Box<CollectionView> {
    let ack = fixture.app.execute(Command::ApplyUpdate {
        collection_id: id.to_owned(),
        taken,
    });
    match ack.unwrap() {
        CommandAck::CollectionUpdated { collection } => collection,
        other => panic!("expected an update: {other:?}"),
    }
}

fn source_url(fixture: &Fixture, id: &str) -> Option<String> {
    let query = Query::ImportSource {
        collection_id: id.to_owned(),
    };
    match fixture.app.query(query).unwrap() {
        QueryResult::ImportSource { url } => url,
        other => panic!("expected a source: {other:?}"),
    }
}

fn requests(items: &[Item]) -> Vec<(String, Request)> {
    items
        .iter()
        .flat_map(|item| match item {
            Item::Request(request) => vec![(String::new(), request.clone())],
            Item::Folder(folder) => requests(&folder.items)
                .into_iter()
                .map(|(_, request)| (folder.name.clone(), request))
                .collect(),
        })
        .collect()
}

#[tokio::test]
async fn a_collection_is_updated_from_the_url_it_came_from() {
    let answer = |paths| Ok(response(200, "application/json", &description(paths)));
    let fixture = Fixture::with_http(
        FakeHttpSender::new()
            .reply(answer(LIST))
            .reply(answer(LIST_V2))
            .reply(answer(LIST_V2)),
    );
    let collection = imported(fixture.app.import_from_url(URL, None).await.unwrap());
    let id = collection.id.clone();
    let url = source_url(&fixture, &id).unwrap();
    assert_eq!(url, "https://shop.example/openapi.json?group=v1");

    let check = || async {
        checked(
            fixture
                .app
                .check_update_from_url(&id, &url, None)
                .await
                .unwrap(),
        )
    };
    let before = fixture
        .store
        .collection(std::path::Path::new(&collection.root));
    let notes = check().await;
    assert_eq!(
        notes,
        ["Changed(Docs) List", "Added One", "Added Cats", "Added Cat"]
    );
    let root = std::path::Path::new(&collection.root);
    assert_eq!(fixture.store.collection(root), before, "only compared");
    let collection = apply(&fixture, &id, Vec::new());
    assert_eq!(collection.id, id);
    assert!(collection.temporary);
    let stored = fixture
        .store
        .collection(std::path::Path::new(&collection.root));
    let names: Vec<_> = requests(&stored.items)
        .into_iter()
        .map(|(folder, request)| format!("{folder}/{}", request.name))
        .collect();
    assert_eq!(names, ["pets/List", "pets/One", "cats/Cats", "cats/Cat"]);

    let notes = check().await;
    assert_eq!(notes.len(), 0, "nothing new: {notes:?}");
}

#[tokio::test]
async fn a_file_updates_a_collection_too() {
    let fixture = Fixture::new();
    fixture.store.add_file("pets.json", description(LIST));
    let with_variable = r#"{"info": {"name": "Pets", "schema":
        "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
        "variable": [{"key": "tenant", "value": "a"}], "item": []}"#;
    fixture.store.add_file("postman.json", with_variable);
    let update = |file: &str| {
        fixture.app.execute(Command::CheckUpdate {
            collection_id: fixture.collection.clone(),
            file: file.into(),
        })
    };
    assert_eq!(source_url(&fixture, &fixture.collection), None);
    let notes = checked(update("pets.json").unwrap());
    assert_eq!(
        notes,
        ["VariableAdded baseUrl", "Added List"],
        "a collection made by hand gains the requests"
    );
    apply(&fixture, &fixture.collection, Vec::new());
    let notes = checked(update("postman.json").unwrap());
    assert_eq!(notes, ["VariableAdded tenant", "Gone List"]);
    apply(&fixture, &fixture.collection, Vec::new());
    let stored = fixture.store.collection(&fixture.root);
    assert_eq!(stored.variables.len(), 2);
    assert_eq!(source_url(&fixture, &fixture.collection), None);
}

#[tokio::test]
async fn nothing_is_written_if_a_changed_request_is_read_only() {
    let fixture = Fixture::new();
    fixture.store.add_file("v1.json", description(LIST));
    fixture.store.add_file("v2.json", description(LIST_V2));
    let collection = imported(
        fixture
            .app
            .execute(Command::ImportCollection {
                file: "v1.json".into(),
                path: Some("pets".into()),
            })
            .unwrap(),
    );
    let root = std::path::Path::new("pets");
    let before = fixture.store.collection(root);
    fixture
        .store
        .mark_read_only(requests(&before.items)[0].1.id);
    let apply = || {
        fixture.app.execute(Command::ApplyUpdate {
            collection_id: collection.id.clone(),
            taken: Vec::new(),
        })
    };
    assert_eq!(apply().unwrap_err().user_text().key, keys::NO_UPDATE);
    fixture
        .app
        .execute(Command::CheckUpdate {
            collection_id: collection.id.clone(),
            file: "v2.json".into(),
        })
        .unwrap();
    for _ in 0..2 {
        assert!(matches!(apply().unwrap_err(), AppError::Store(_)));
        assert_eq!(fixture.store.collection(root), before);
    }
}

#[tokio::test]
async fn addresses_with_a_secret_are_remembered_without_their_query() {
    let fixture = Fixture::with_http(FakeHttpSender::new().reply(Ok(response(
        200,
        "application/json",
        &description(LIST),
    ))));
    let url = "https://shop.example/openapi.json?access_token=abc&group=v1";
    let collection = imported(fixture.app.import_from_url(url, None).await.unwrap());
    assert_eq!(
        source_url(&fixture, &collection.id).unwrap(),
        "https://shop.example/openapi.json"
    );
}

#[tokio::test]
async fn the_user_decides_where_both_changed_something() {
    let fixture = Fixture::new();
    fixture.store.add_file("v1.json", description(LIST));
    fixture.store.add_file("v2.json", description(LIST_V2));
    let collection = imported(
        fixture
            .app
            .execute(Command::ImportCollection {
                file: "v1.json".into(),
                path: Some("pets".into()),
            })
            .unwrap(),
    );
    let root = std::path::Path::new("pets");
    let mut request = requests(&fixture.store.collection(root).items)[0].1.clone();
    request.docs = "Mine".into();
    fixture
        .app
        .execute(Command::SaveRequest {
            collection_id: collection.id.clone(),
            request: crate::view::RequestDraft::from_request(&request, false),
        })
        .unwrap();
    let ack = fixture
        .app
        .execute(Command::CheckUpdate {
            collection_id: collection.id.clone(),
            file: "v2.json".into(),
        })
        .unwrap();
    let CommandAck::UpdateChecked { notes } = ack else {
        panic!("expected a comparison");
    };
    let note = &notes[0];
    assert_eq!(note.kind, UpdateKindView::Conflict);
    assert_eq!(note.method.as_deref(), Some("GET"));
    assert_eq!(note.mine.as_deref(), Some("Mine"));
    assert_eq!(note.theirs.as_deref(), Some("All pets."));
    let taken = TakenFieldView {
        request_id: note.request_id.clone().unwrap(),
        field: note.field.unwrap(),
    };
    apply(&fixture, &collection.id, vec![taken]);
    let stored = fixture.store.collection(root);
    assert_eq!(requests(&stored.items)[0].1.docs, "All pets.");
}

#[test]
fn fields_have_the_same_names_on_both_sides() {
    use cdog_domain::source::SourceField;
    for field in SourceField::ALL {
        let view = SourceFieldView::from(field);
        assert_eq!(SourceField::from(view), field);
        assert_eq!(
            serde_json::to_value(view).unwrap(),
            serde_json::json!(field.as_str())
        );
    }
}

const TYPED: &str = r##""/pets": {"get": {"summary": "List", "responses": {"200": {
    "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Pet"}}}}}}}},
    "components": {"schemas": {"Pet": {"required": ["id"],
    "properties": {"id": {"type": "integer"}}}}"##;

/// The findings for the only request of a collection.
async fn findings(fixture: &Fixture, id: &str) -> Option<crate::view::SchemaCheckView> {
    let plan = crate::RunPlan::default();
    let mut found = None;
    let run = fixture.app.prepare_run(id, &plan).unwrap();
    fixture
        .app
        .run_prepared(
            &run,
            &plan,
            |_, _, execution| {
                let crate::view::RunOutcomeView::Completed(view) = execution.into_view() else {
                    panic!("expected a response");
                };
                found = view.schema;
            },
            &std::sync::atomic::AtomicBool::new(false),
        )
        .await;
    found
}

#[tokio::test]
async fn responses_are_compared_with_the_imported_description() {
    let json = |body: &str| Ok(response(200, "application/json", body));
    let http = FakeHttpSender::new()
        .reply(json(&description(LIST)))
        .reply(json(r#"{"id": "x"}"#))
        .reply(json(&description(TYPED)))
        .reply(json(r#"{"id": "x", "owner": "Eve"}"#))
        .reply(json(r#"{"id": "x", "owner": "Eve"}"#))
        .reply(json(r#"{"id": 1, "owner": "Eve"}"#));
    let fixture = Fixture::with_http(http);
    let id = imported(fixture.app.import_from_url(URL, None).await.unwrap()).id;
    // Nothing is documented about this request yet.
    assert_eq!(findings(&fixture, &id).await, None);

    // The update brings it, for the request that was already there.
    let check = fixture.app.check_update_from_url(&id, URL, None).await;
    checked(check.unwrap());
    apply(&fixture, &id, Vec::new());
    let view = findings(&fixture, &id).await.unwrap();
    assert_eq!((view.more, &view.error), (0, &None));
    let found: Vec<_> = view
        .findings
        .iter()
        .map(|finding| (finding.place.as_str(), finding.text.key, finding.hint))
        .collect();
    assert_eq!(
        found,
        [
            ("$.id", keys::SCHEMA_TYPE, false),
            ("$.owner", keys::SCHEMA_UNDOCUMENTED, true),
        ]
    );

    // In a run it is a test, if wanted; hints do not fail it.
    let plan = crate::RunPlan {
        check_schema: true,
        ..crate::RunPlan::default()
    };
    let report = fixture.app.run(&id, &plan).await.unwrap();
    let test = &report.results[0].tests[0];
    assert_eq!(
        test.message.as_deref(),
        Some("$.id: expected integer, got string")
    );
    assert!(!report.results[0].passed(true));
    let report = fixture.app.run(&id, &plan).await.unwrap();
    assert!(report.results[0].tests[0].passed);
}
