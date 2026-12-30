//! What a gRPC server offers.

/// A method that can be called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrpcMethod {
    /// Full name of its service, e.g. `shop.Orders`.
    pub service: String,
    /// Its name, e.g. `Get`.
    pub name: String,
    /// The client may send several messages.
    pub takes_stream: bool,
    /// The server may answer with several messages.
    pub gives_stream: bool,
    /// The server described it itself; otherwise a `.proto` file did.
    pub from_server: bool,
    /// A message to start from, as JSON.
    pub example: String,
}
