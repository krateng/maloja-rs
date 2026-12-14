use itertools::Itertools;
use sea_orm::{ColumnFromStrErr, DeriveActiveEnum, DeriveValueType, EnumIter, TryGetable};
use serde::Serialize;
use std::collections::HashSet;
use std::fmt::{Display, Formatter};
use std::str::FromStr;
use url::Host;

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


