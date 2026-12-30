use std::sync::Arc;

use tokio::runtime::Handle;

use super::*;
use crate::app::Ports;
use crate::ports::{DefaultSettings, GrpcMethod, NoAssist, NoCookieStore, NoHistory};
use crate::testing::{FakeBrowserLogin, FakeHttpSender, FakeScriptRunner, FakeVault, MemoryStore};
use crate::text::keys;
use crate::view::{AuthDraft, BodyDraft, VariableDraft};

async fn list(
    fake: FakeHttpSender,
    request: &OutgoingRequest,
) -> (Result<Vec<GrpcMethodView>, UserText>, Arc<FakeHttpSender>) {
    let fake = Arc::new(fake);
    let app = App::new(
        Ports {
            http: Arc::clone(&fake),
            store: MemoryStore::new(),
            vault: FakeVault::default(),
            login: FakeBrowserLogin::new(),
            scripts: FakeScriptRunner::new(),
            assist: NoAssist,
            history: NoHistory,
            settings: DefaultSettings,
            cookies: Box::new(NoCookieStore),
        },
        Handle::current(),
    );
    (app.grpc_methods(request).await, fake)
}

fn method() -> GrpcMethod {
    GrpcMethod {
        service: "shop.Orders".into(),
        name: "Get".into(),
        takes_stream: false,
        gives_stream: true,
        from_server: true,
        example: "{}".into(),
    }
}

#[tokio::test]
async fn methods_are_listed_with_the_variables_and_authentication_of_the_request() {
    let mut request = OutgoingRequest::get("{{base}}");
    request.variables = vec![VariableDraft {
        name: "base".into(),
        value: "grpc://localhost:1".into(),
        enabled: true,
        secret: false,
    }];
    request.auth = AuthDraft::Bearer {
        token: "abc".into(),
    };
    // The body is not needed yet, so it may be unusable.
    request.body = BodyDraft::Json {
        content: "{{unknown}}".into(),
    };
    let fake = FakeHttpSender::new().with_grpc_methods(Ok(vec![method()]));
    let (methods, fake) = list(fake, &request).await;
    let methods = methods.unwrap();
    assert_eq!(methods, [GrpcMethodView::from(method())]);
    assert!(methods[0].gives_stream && !methods[0].takes_stream);
    assert!(methods[0].from_server);
    let sent = fake.sent();
    assert_eq!(sent[0].url.as_str(), "grpc://localhost:1");
    assert_eq!(sent[0].headers[0].value, "Bearer abc");
    assert!(sent[0].body.is_none());
}

#[tokio::test]
async fn why_there_are_no_methods_is_told() {
    let http = OutgoingRequest::get("http://localhost");
    let (error, fake) = list(FakeHttpSender::new(), &http).await;
    assert_eq!(error.unwrap_err().key, keys::URL_SCHEME);
    assert_eq!(fake.sent().len(), 0);

    let failed = Err(crate::TransportError::GrpcSchema("no".into()));
    let fake = FakeHttpSender::new().with_grpc_methods(failed);
    let (error, _) = list(fake, &OutgoingRequest::get("grpc://localhost")).await;
    assert_eq!(error.unwrap_err().key, keys::GRPC_SCHEMA);
}
