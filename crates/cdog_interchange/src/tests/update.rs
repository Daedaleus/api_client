use cdog_domain::auth::Auth;
use cdog_domain::collection::HeaderEntry;
use cdog_domain::script::Scripts;

use super::*;
use crate::import::import_collection;

/// A description with these paths and `extra` keys at the top level.
fn description(paths: &str, extra: &str) -> Collection {
    let text = format!(
        r#"{{"openapi": "3.0.4", "info": {{"title": "Shop"}}, "paths": {{{paths}}}{extra}}}"#
    );
    import_collection(&text).unwrap().collection
}

fn shop(paths: &str) -> Collection {
    description(paths, "")
}

const LIST: &str = r#""/pets": {"get": {"summary": "List", "tags": ["pets"]}}"#;
const ADD: &str = r#""/pets/new": {"post": {"summary": "Add", "tags": ["pets"], "requestBody":
    {"content": {"application/json": {"example": {"name": "Rex"}}}}}}"#;
const ADD_V2: &str = r#""/pets/new": {"post": {"summary": "Add", "tags": ["pets"],
    "description": "Adds a pet.",
    "parameters": [{"name": "dry", "in": "query", "required": true, "example": "yes"}],
    "requestBody": {"content": {"application/json": {"example": {"name": "Rex", "age": 3}}}}}}"#;

fn request<'a>(collection: &'a mut Collection, name: &str) -> &'a mut Request {
    fn find<'a>(items: &'a mut [Item], name: &str) -> Option<&'a mut Request> {
        items.iter_mut().find_map(|item| match item {
            Item::Request(request) => (request.name == name).then_some(request),
            Item::Folder(folder) => find(&mut folder.items, name),
        })
    }
    find(&mut collection.items, name).unwrap()
}

/// An update in which the user's version always stays.
fn update(current: &Collection, known: &[SourceRequest], imported: &Collection) -> Update {
    super::update(current, known, imported, &Taken::new())
}

fn kinds(update: &Update) -> Vec<(&str, NoteKind)> {
    update
        .notes
        .iter()
        .map(|note| (note.item.as_str(), note.kind))
        .collect()
}

#[test]
fn an_unchanged_source_changes_nothing() {
    let current = shop(&[LIST, ADD].join(","));
    let known = source_of(&current);
    let result = update(&current, &known, &shop(&[LIST, ADD].join(",")));
    assert_eq!(
        result,
        Update {
            source: known,
            ..Update::default()
        }
    );
}

#[test]
fn untouched_fields_follow_the_source_and_the_users_settings_stay() {
    let mut current = shop(&[LIST, ADD].join(","));
    let known = source_of(&current);
    let scripts = Scripts {
        post_response: "log('mine')".into(),
        ..Scripts::default()
    };
    let add = request(&mut current, "Add");
    add.auth = Auth::Bearer {
        token: "{{mine}}".into(),
    };
    add.scripts = scripts.clone();
    add.variables.push(Variable::plain("own", "1"));
    let mine = add.clone();

    let result = update(&current, &known, &shop(&[LIST, ADD_V2].join(",")));
    assert_eq!(
        kinds(&result),
        [
            ("Add", NoteKind::Updated(SourceField::Url)),
            ("Add", NoteKind::Updated(SourceField::Body)),
            ("Add", NoteKind::Updated(SourceField::Docs)),
        ]
    );
    let [changed] = result.changed.as_slice() else {
        panic!("one request changed: {:?}", result.changed);
    };
    assert_eq!(changed.id, mine.id);
    assert_eq!(changed.auth, mine.auth);
    assert_eq!(changed.scripts, scripts);
    assert_eq!(changed.url, "{{baseUrl}}/pets/new?dry={{dry}}");
    assert_eq!(changed.docs, "Adds a pet.");
    assert!(matches!(&changed.body, Body::Json(text) if text.contains("age")));
    assert_eq!(
        changed.variables,
        [Variable::plain("own", "1"), Variable::plain("dry", "yes")],
        "a variable the new URL needs is added"
    );
}

#[test]
fn what_the_user_changed_stays_and_is_pointed_out_once() {
    let mut current = shop(ADD);
    let known = source_of(&current);
    let add = request(&mut current, "Add");
    add.body = Body::Json("{\"name\": \"Bello\"}".into());
    add.name = "Add a dog".into();
    add.headers.push(HeaderEntry {
        name: "X-Mine".into(),
        value: "1".into(),
        enabled: true,
    });

    let result = update(&current, &known, &shop(ADD_V2));
    assert_eq!(
        kinds(&result),
        [
            ("Add a dog", NoteKind::Updated(SourceField::Url)),
            ("Add a dog", NoteKind::Kept(SourceField::Body)),
            ("Add a dog", NoteKind::Updated(SourceField::Docs)),
        ],
        "name and headers were changed by the user only"
    );
    let changed = &result.changed[0];
    assert!(matches!(&changed.body, Body::Json(text) if text.contains("Bello")));
    assert_eq!(changed.name, "Add a dog");
    assert_eq!(changed.headers.len(), 1);

    *request(&mut current, "Add a dog") = changed.clone();
    let again = update(&current, &result.source, &shop(ADD_V2));
    assert_eq!((again.changed.len(), again.notes.len()), (0, 0));
}

#[test]
fn the_user_can_take_the_version_of_the_source() {
    let mut current = shop(ADD);
    let known = source_of(&current);
    let add = request(&mut current, "Add");
    add.body = Body::Json("{\"name\": \"Bello\"}".into());
    add.docs = "Mine".into();
    let id = add.id;

    let kept = update(&current, &known, &shop(ADD_V2));
    let body = &kept.notes[1];
    assert_eq!(body.kind, NoteKind::Kept(SourceField::Body));
    assert_eq!(
        (body.request, body.method.as_deref()),
        (Some(id), Some("POST"))
    );
    let versions = body.versions.as_ref().unwrap();
    assert!(versions.mine.contains("Bello"));
    assert!(versions.theirs.contains("age"));

    let taken = Taken::from([(id, SourceField::Body)]);
    let result = super::update(&current, &known, &shop(ADD_V2), &taken);
    assert_eq!(
        kinds(&result),
        [
            ("Add", NoteKind::Updated(SourceField::Url)),
            ("Add", NoteKind::Updated(SourceField::Body)),
            ("Add", NoteKind::Kept(SourceField::Docs)),
        ]
    );
    assert!(matches!(&result.changed[0].body, Body::Json(text) if text.contains("age")));
    assert_eq!(result.changed[0].docs, "Mine");
}

#[test]
fn fields_are_shown_as_text() {
    use cdog_domain::collection::{FormField, GraphQl, MultipartField};
    let row = |name: &str, enabled| FormField {
        name: name.into(),
        value: "1".into(),
        enabled,
    };
    let file = |file| MultipartField {
        name: "f".into(),
        value: "a.png".into(),
        enabled: true,
        file,
    };
    let graphql = GraphQl {
        query: "{ me }".into(),
        variables: "{}".into(),
        operation: String::new(),
    };
    let bodies = [
        (Body::None, ""),
        (Body::Text("hi".into()), "hi"),
        (Body::Binary("a.bin".into()), "@a.bin"),
        (
            Body::Form(vec![row("a", true), row("b", false)]),
            "a=1\n# b=1",
        ),
        (
            Body::Multipart(vec![file(true), file(false)]),
            "f=@a.png\nf=a.png",
        ),
        (Body::GraphQl(graphql), "{ me }\n\n{}"),
    ];
    for (body, text) in bodies {
        assert_eq!(body_text(&body), text);
    }
    let mut request = Request::new("Add");
    request.url = "https://shop.example".into();
    request.headers.push(HeaderEntry {
        name: "X-A".into(),
        value: "1".into(),
        enabled: true,
    });
    request.docs = "Docs".into();
    let texts = SourceField::ALL.map(|field| field_text(&request, field));
    assert_eq!(
        texts,
        ["Add", "GET https://shop.example", "X-A: 1", "", "Docs"]
    );
}

#[test]
fn new_requests_are_added_and_missing_ones_stay() {
    let current = shop(LIST);
    let known = source_of(&current);
    let result = update(&current, &known, &shop(ADD));
    assert_eq!(
        kinds(&result),
        [("Add", NoteKind::Added), ("List", NoteKind::Gone)]
    );
    let [added] = result.added.as_slice() else {
        panic!("one request added");
    };
    assert_eq!(added.folders.len(), 1);
    assert_eq!(added.folders[0].name, "pets");
    assert_eq!(added.folders[0].items.len(), 0);
    assert_eq!(result.changed.len(), 0);
    assert_eq!(result.source.len(), 2, "both are remembered");
}

#[test]
fn a_request_the_user_deleted_does_not_come_back() {
    let mut current = shop(&[LIST, ADD].join(","));
    let known = source_of(&current);
    let Item::Folder(pets) = &mut current.items[0] else {
        panic!("a folder");
    };
    pets.items.remove(0);
    let result = update(&current, &known, &shop(&[LIST, ADD].join(",")));
    assert_eq!((result.added.len(), result.notes.len()), (0, 0));
    assert_eq!(result.source, known);
}

#[test]
fn collections_imported_before_the_app_kept_track_only_gain() {
    let mut current = shop(ADD);
    request(&mut current, "Add").docs = "My notes".into();
    let mut own = Request::new("Mine");
    own.url = "{{baseUrl}}/mine".into();
    current.items.push(Item::Request(own));
    let result = update(&current, &[], &shop(&[LIST, ADD_V2].join(",")));
    assert_eq!(
        kinds(&result),
        [
            ("List", NoteKind::Added),
            ("Add", NoteKind::Kept(SourceField::Url)),
            ("Add", NoteKind::Kept(SourceField::Body)),
            ("Add", NoteKind::Kept(SourceField::Docs)),
        ],
        "the user's own request is not mentioned"
    );
    assert_eq!(result.source.len(), 2);
}

#[test]
fn requests_with_the_same_url_are_told_apart_by_name() {
    let entry = |name: &str| {
        let mut request = Request::new(name);
        request.url = "https://shop.example/login".into();
        Item::Request(request)
    };
    let mut current = shop("");
    current.items = vec![entry("works"), entry("wrong password")];
    let known = source_of(&current);
    let mut newer = shop("");
    newer.items = vec![entry("wrong password"), entry("locked"), entry("works")];
    let result = update(&current, &known, &newer);
    assert_eq!(kinds(&result), [("locked", NoteKind::Added)]);
    assert_eq!(result.source[0].id, known[1].id);
    assert_eq!(result.source[2].id, known[0].id);
}

#[test]
fn new_requests_keep_the_auth_they_need() {
    let secured = |paths: &str| {
        description(
            paths,
            r#", "security": [{"b": []}], "components": {"securitySchemes": {"b":
                {"type": "http", "scheme": "bearer"}}}"#,
        )
    };
    let imported = secured(&[LIST, ADD].join(","));
    // Imported when the description had no auth yet.
    let mut current = shop(LIST);
    let known = source_of(&current);
    let added = |current: &Collection| {
        update(current, &known, &imported).added[0]
            .request
            .auth
            .clone()
    };
    assert!(matches!(added(&current), Auth::Bearer { .. }));
    current.auth = Auth::Basic {
        username: "me".into(),
        password: "{{password}}".into(),
    };
    assert_eq!(added(&current), Auth::Inherit, "the user's auth applies");
}

#[test]
fn new_collection_variables_are_added_and_values_stay() {
    let mut current = shop(LIST);
    current.variables[0].value = "https://mine.example".into();
    let mut newer = shop(LIST);
    newer.variables.push(Variable::plain("tenant", "a"));
    let result = update(&current, &source_of(&current), &newer);
    assert_eq!(result.variables, [Variable::plain("tenant", "a")]);
    assert_eq!(kinds(&result), [("tenant", NoteKind::VariableAdded)]);
}

#[test]
fn fingerprints_are_stable_across_versions_and_line_ends() {
    let mut request = Request::new("Add");
    request.url = "https://shop.example/pets".into();
    request.body = Body::Json("{\n}".into());
    let before = fingerprints(&request);
    // Stored in files: another value would make every request look edited.
    assert_eq!(before.get(SourceField::Name), "e3ee51bbf75148c6");
    request.body = Body::Json("{\r\n}\r\n".into());
    assert_eq!(fingerprints(&request), before);
}

#[test]
fn every_kind_of_body_has_its_own_fingerprint() {
    use cdog_domain::collection::{FormField, GraphQl, MultipartField};
    let field = |file| MultipartField {
        name: "a".into(),
        value: "b".into(),
        enabled: true,
        file,
    };
    let bodies = [
        Body::None,
        Body::Json("a".into()),
        Body::Text("a".into()),
        Body::Binary("a".into()),
        Body::Form(vec![FormField {
            name: "a".into(),
            value: "b".into(),
            enabled: true,
        }]),
        Body::Multipart(vec![field(false)]),
        Body::Multipart(vec![field(true)]),
        Body::GraphQl(GraphQl {
            query: "a".into(),
            ..GraphQl::default()
        }),
    ];
    let prints: std::collections::HashSet<String> = bodies
        .iter()
        .map(|body| {
            let mut request = Request::new("x");
            request.body = body.clone();
            fingerprint(&request, SourceField::Body)
        })
        .collect();
    assert_eq!(prints.len(), bodies.len());
}
