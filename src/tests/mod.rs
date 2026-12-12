use crate::configuration::app_state::ApplicationFolders;
use crate::{AppState, setup};
use tempfile::TempDir;

mod api;
mod fixtures;
mod import;
mod parsing;

fn create_sandbox() -> TempDir {
    tempfile::Builder::new().prefix("test-maloja-").tempdir_in("/dev/shm").unwrap()
}

pub(crate) async fn common() -> AppState {
    // create ram directories so we dont have constant disk access
    let folders = ApplicationFolders {
        data: create_sandbox().path().to_owned(),
        config: create_sandbox().path().to_owned(),
        logs: create_sandbox().path().to_owned(),
    };

    let mut state = AppState::new(Some(folders)).await.unwrap();

    setup(true, &mut state).await.unwrap();

    state
}
