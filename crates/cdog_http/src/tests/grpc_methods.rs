use super::*;
use crate::grpc::tests::{ITEM, Reflection, protos, request, serve};
use crate::{DEFAULT_TIMEOUT, ReqwestSender};
use cdog_app::{HttpSender, TransportError};
use prost_reflect::DynamicMessage;
use std::path::Path;

async fn listed(port: u16, dir: Option<&Path>) -> Result<Vec<GrpcMethod>, TransportError> {
    let mut request = request(port, "Get", "", dir);
    request.url.set_path("");
    let sender = ReqwestSender::new(DEFAULT_TIMEOUT).unwrap();
    sender.grpc_methods(request).await
}

fn names(methods: &[GrpcMethod]) -> Vec<String> {
    methods
        .iter()
        .map(|method| format!("{}/{}", method.service, method.name))
        .collect()
}

const ORDERS: [&str; 3] = ["shop.Orders/Get", "shop.Orders/List", "shop.Orders/Add"];

#[tokio::test]
async fn proto_files_name_the_methods() {
    let (port, _) = serve(Reflection::Off).await;
    let dir = protos();
    let methods = listed(port, Some(dir.path())).await.unwrap();
    assert_eq!(names(&methods), ORDERS);
    let streams: Vec<_> = methods
        .iter()
        .map(|method| (method.takes_stream, method.gives_stream))
        .collect();
    assert_eq!(streams, [(false, false), (false, true), (true, false)]);
    assert!(methods.iter().all(|method| !method.from_server));
    // The fields in the order of the schema; a list for a stream.
    let get = "{\n  \"id\": \"\",\n  \"at\": \"1970-01-01T00:00:00Z\"\n}";
    assert_eq!(methods[0].example, get);
    let add: Value = serde_json::from_str(&methods[2].example).unwrap();
    assert_eq!(add, json!([{"name": "", "count": 0}]));
}

#[tokio::test]
async fn the_server_names_its_methods() {
    let (port, _) = serve(Reflection::Alpha).await;
    let empty = tempfile::tempdir().unwrap();
    let methods = listed(port, Some(empty.path())).await.unwrap();
    assert_eq!(names(&methods), ORDERS);
    assert!(methods.iter().all(|method| method.from_server));
}

#[tokio::test]
async fn files_and_server_add_up() {
    let (port, _) = serve(Reflection::Alpha).await;
    let dir = tempfile::tempdir().unwrap();
    let other = format!("{ITEM}\nservice Items {{ rpc Find(Item) returns (Item); }}");
    std::fs::write(dir.path().join("item.proto"), other).unwrap();
    let methods = listed(port, Some(dir.path())).await.unwrap();
    assert_eq!(names(&methods)[0], "common.Items/Find");
    assert_eq!(names(&methods)[1..], ORDERS);
    let from_server: Vec<_> = methods.iter().map(|method| method.from_server).collect();
    assert_eq!(from_server, [false, true, true, true]);
}

#[tokio::test]
async fn without_files_and_reflection_there_is_an_error() {
    let (port, _) = serve(Reflection::Off).await;
    let error = listed(port, None).await.unwrap_err();
    assert_eq!(error, TransportError::GrpcSchema(String::new()));
}

#[test]
fn an_example_fits_its_message() {
    let dir = tempfile::tempdir().unwrap();
    let proto = r#"
syntax = "proto3";
package demo;
import "google/protobuf/any.proto";
import "google/protobuf/duration.proto";
import "google/protobuf/empty.proto";
import "google/protobuf/field_mask.proto";
import "google/protobuf/struct.proto";
import "google/protobuf/wrappers.proto";
service Demo { rpc Run(Everything) returns (Everything); }
enum Color { RED = 0; BLUE = 1; }
message Everything {
  bool flag = 1;
  optional int64 big = 2;
  bytes raw = 3;
  Color color = 4;
  repeated Inner inners = 5;
  map<string, Inner> by_name = 6;
  oneof choice { string text = 7; Inner inner = 8; }
  Everything again = 9;
  google.protobuf.Any any = 10;
  google.protobuf.Duration wait = 11;
  google.protobuf.Empty nothing = 12;
  google.protobuf.FieldMask mask = 13;
  google.protobuf.Struct object = 14;
  google.protobuf.Value value = 15;
  google.protobuf.ListValue list = 16;
  google.protobuf.BoolValue maybe = 17;
  google.protobuf.Int32Value number = 18;
  google.protobuf.StringValue word = 19;
}
message Inner { double weight = 1; }
"#;
    std::fs::write(dir.path().join("demo.proto"), proto).unwrap();
    let mut compiler = protox::Compiler::new([dir.path()]).unwrap();
    compiler.include_imports(true);
    compiler.open_file("demo.proto").unwrap();
    let pool = compiler.descriptor_pool();
    let service = pool.get_service_by_name("demo.Demo").unwrap();
    let methods = list(&[Offer {
        service,
        from_server: false,
    }]);
    let example: Value = serde_json::from_str(&methods[0].example).unwrap();
    assert_eq!(
        example,
        json!({
            "flag": false, "big": 0, "raw": "", "color": "RED",
            "inners": [{"weight": 0}], "byName": {}, "text": "",
            "wait": "0s", "nothing": {}, "mask": "", "object": {}, "value": null,
            "list": [], "maybe": false, "number": 0, "word": "",
        })
    );
    let input = pool.get_message_by_name("demo.Everything").unwrap();
    DynamicMessage::deserialize(input, example).unwrap();
}
