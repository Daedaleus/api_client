//! The methods of a gRPC server as the UI offers them.

use serde::Serialize;

use crate::ports::GrpcMethod;

/// A method to choose; the URL then ends with `/service/name`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GrpcMethodView {
    /// Full name of its service, e.g. `shop.Orders`.
    pub service: String,
    /// Its name.
    pub name: String,
    /// It takes several messages (a list).
    pub takes_stream: bool,
    /// It gives several messages.
    pub gives_stream: bool,
    /// The server described it itself; otherwise a `.proto` file did.
    pub from_server: bool,
    /// A body to start from (JSON).
    pub example: String,
}

impl From<GrpcMethod> for GrpcMethodView {
    fn from(method: GrpcMethod) -> Self {
        Self {
            service: method.service,
            name: method.name,
            takes_stream: method.takes_stream,
            gives_stream: method.gives_stream,
            from_server: method.from_server,
            example: method.example,
        }
    }
}
