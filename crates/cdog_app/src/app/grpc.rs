//! Lists the methods of the gRPC server a request is for.

use super::App;
use crate::ports::{BrowserLogin, CollectionStore, HttpSender, ScriptRunner, SecretVault};
use crate::ports::{HistoryStore, ScriptAssist, SettingsStore};
use crate::text::UserText;
use crate::view::{GrpcMethodView, OutgoingRequest};

impl<
    H: HttpSender,
    S: CollectionStore,
    V: SecretVault,
    B: BrowserLogin,
    R: ScriptRunner,
    A: ScriptAssist,
    Y: HistoryStore,
    Z: SettingsStore,
> App<H, S, V, B, R, A, Y, Z>
{
    /// The methods at the request's URL (which need not name one yet),
    /// asked for with the request's headers and authentication.
    ///
    /// # Errors
    /// The text to show if the request is not usable, or neither the
    /// collection's `.proto` files nor the server describe any method.
    pub async fn grpc_methods(
        &self,
        outgoing: &OutgoingRequest,
    ) -> Result<Vec<GrpcMethodView>, UserText> {
        let prepared = self
            .prepare_grpc_list(outgoing)
            .map_err(|error| error.user_text())?;
        let mut request = prepared.request;
        self.inner
            .add_token(&mut request, prepared.oauth.as_ref())
            .await?;
        let methods = self.inner.http.grpc_methods(request).await;
        methods
            .map(|methods| methods.into_iter().map(GrpcMethodView::from).collect())
            .map_err(|error| error.user_text())
    }
}

#[cfg(test)]
#[path = "../tests/app_grpc.rs"]
mod tests;
