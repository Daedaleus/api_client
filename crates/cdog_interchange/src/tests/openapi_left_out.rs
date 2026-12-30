use serde_json::json;

use super::super::schema::Document;
use crate::import::SkippedKind;

fn of(root: &serde_json::Value) -> Vec<SkippedKind> {
    super::of(&Document::new(root), root)
}

#[test]
fn other_files_and_calls_of_the_server_are_pointed_out() {
    let root = json!({
        "webhooks": {"paid": {}},
        "paths": {"/a": {
            "get": {"parameters": [{"$ref": "common.yaml#/Page"}, {"$ref": "#/components/x"}]},
            "post": {"callbacks": {"done": {}, "failed": {}},
                "requestBody": {"$ref": "common.yaml#/Body"}},
            "put": {"requestBody": {"$ref": "./put.yaml"}}
        }}
    });
    assert_eq!(
        of(&root),
        [
            SkippedKind::OtherFile("common.yaml".into()),
            SkippedKind::OtherFile("./put.yaml".into()),
            SkippedKind::ServerCalls(3),
        ]
    );
    assert_eq!(of(&json!({"paths": {}})), []);
}
