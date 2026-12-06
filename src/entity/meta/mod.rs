use sea_orm::{DeriveActiveEnum, EnumIter};
use serde::{Deserialize, Serialize};

pub mod version;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, EnumIter, Hash, Serialize, Deserialize, DeriveActiveEnum,
)]
#[sea_orm(rs_type = "String", db_type = "Text", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MetaKey {
    //AppVersionMajor,
    //AppVersionMinor,
    //AppVersionPatch,
    NormalizationVersion,
}
