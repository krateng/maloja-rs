pub mod auth;
pub mod get_or_create;
mod helpers;
pub mod history;
pub mod info;
pub mod media;
pub mod meta;
pub mod normalize;
pub mod resolve;
pub mod scrobbles;
pub mod search;
pub mod stats;
mod thirdparty;

use crate::configuration::app_state::ApplicationFolders;
use crate::database::connect;
use crate::database::errors::MalojaError;
use sea_orm::DatabaseConnection;

#[derive(Clone)]
pub struct MalojaDB {
    connection: DatabaseConnection,
}

impl MalojaDB {
    pub async fn new(folders: &ApplicationFolders) -> Result<MalojaDB, MalojaError> {
        Ok(Self { connection: connect(folders).await? })
    }
}
