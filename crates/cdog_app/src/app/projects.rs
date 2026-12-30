//! Projects: which collections belong together. The app keeps no list of
//! open projects; each command reads the file anew.

use std::path::Path;

use super::App;
use crate::command::CommandAck;
use crate::error::AppError;
use crate::ports::{
    BrowserLogin, CollectionStore, HistoryStore, HttpSender, OpenedProject, ProjectChange,
    ScriptAssist, ScriptRunner, SecretVault, SettingsStore,
};
use crate::view::collection::non_empty;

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
    pub(super) fn open_project(&self, path: &str) -> Result<CommandAck, AppError> {
        Ok(changed(&self.inner.store.open_project(Path::new(path))?))
    }

    pub(super) fn create_project(&self, path: &str, name: &str) -> Result<CommandAck, AppError> {
        let name = non_empty(name)?;
        let project = self.inner.store.create_project(Path::new(path), name)?;
        Ok(changed(&project))
    }

    pub(super) fn rename_project(&self, path: &str, name: &str) -> Result<CommandAck, AppError> {
        let name = non_empty(name)?;
        self.change_project(path, &ProjectChange::Rename(name.to_owned()))
    }

    pub(super) fn change_project(
        &self,
        path: &str,
        change: &ProjectChange,
    ) -> Result<CommandAck, AppError> {
        let project = self.inner.store.change_project(Path::new(path), change)?;
        Ok(changed(&project))
    }
}

fn changed(project: &OpenedProject) -> CommandAck {
    CommandAck::ProjectChanged {
        project: project.into(),
    }
}

#[cfg(test)]
#[path = "../tests/app_projects.rs"]
mod tests;
