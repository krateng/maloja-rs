use sea_orm::{DeriveActiveEnum, EnumIter};
use serde::Serialize;

pub mod server;


#[derive(Eq, PartialEq, Hash, Debug, Clone, DeriveActiveEnum, EnumIter, Serialize)]
#[sea_orm(rs_type = "String", db_type = "Text", rename_all = "snake_case")]
pub enum ThirdPartyApiKind {
    Local,
    AudioScrobbler,
    Spotify,
    AudioDB,
    Deezer,
    MusicBrainzWS,
    Subsonic,
}
