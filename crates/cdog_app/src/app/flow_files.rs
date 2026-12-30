//! The flow files of a collection for the editor: reading, creating,
//! saving and deleting them. A flow is identified by its name.

use super::App;
use crate::command::{CommandAck, QueryResult};
use crate::error::AppError;
use crate::ports::{
    BrowserLogin, CollectionStore, FlowFile, HistoryStore, HttpSender, OpenedCollection,
    ScriptAssist, ScriptRunner, SecretVault, SettingsStore,
};

impl<H, S, V, B, R, A, Y, Z> App<H, S, V, B, R, A, Y, Z>
where
    H: HttpSender,
    S: CollectionStore,
    V: SecretVault,
    B: BrowserLogin,
    R: ScriptRunner,
    A: ScriptAssist,
    Y: HistoryStore,
    Z: SettingsStore,
{
    pub(super) fn query_flow(
        &self,
        collection_id: &str,
        name: &str,
    ) -> Result<QueryResult, AppError> {
        let opened = self.current(collection_id)?;
        let source = self.inner.store.read_text(&flow(&opened, name)?.path)?;
        Ok(QueryResult::Flow { source })
    }

    /// Creates a flow; `created_id` of the answer is its name, which follows
    /// from the file name.
    pub(super) fn create_flow(
        &self,
        collection_id: &str,
        name: &str,
        source: &str,
    ) -> Result<CommandAck, AppError> {
        let opened = self.current(collection_id)?;
        let created = self.inner.store.create_flow(&opened.root, name, source)?;
        let opened = self.inner.store.open(&opened.root)?;
        Ok(CommandAck::CollectionChanged {
            collection: Box::new(self.view(&opened)),
            created_id: Some(created),
        })
    }

    pub(super) fn save_flow(
        &self,
        collection_id: &str,
        name: &str,
        source: &str,
    ) -> Result<CommandAck, AppError> {
        let opened = self.current(collection_id)?;
        let path = &flow(&opened, name)?.path;
        self.inner.store.write_file(path, source.as_bytes())?;
        Ok(CommandAck::FlowSaved)
    }

    /// Moves a flow to the trash.
    pub(super) fn delete_flow(
        &self,
        collection_id: &str,
        name: &str,
    ) -> Result<CommandAck, AppError> {
        let opened = self.current(collection_id)?;
        self.inner.store.remove(&flow(&opened, name)?.path)?;
        self.reload(&opened.root, None)
    }
}

/// The flow called `name`. Only listed files can be read or written, so a
/// name is never a path.
fn flow<'a>(opened: &'a OpenedCollection, name: &str) -> Result<&'a FlowFile, AppError> {
    opened
        .flows
        .iter()
        .find(|flow| flow.name == name)
        .ok_or_else(|| AppError::NoFlow(Some(name.to_owned())))
}

#[cfg(test)]
#[path = "../tests/app_flow_files.rs"]
mod tests;
