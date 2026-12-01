use reqwest::Url;
use sea_orm::{ActiveModelBehavior, DeriveEntityModel, DeriveRelation, EnumIter};
use sea_orm::entity::prelude::*;
use serde::Serialize;
use crate::entity::media::FileIdentifier;

#[derive(Eq, PartialEq, Hash, Debug, Clone, DeriveEntityModel, Serialize)]
#[sea_orm(table_name = "media_artwork")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: u32,

    // make these unique? or allow multiple for fallback?
    pub artist_id: Option<u32>,
    pub album_id: Option<u32>,
    pub track_id: Option<u32>,

    // url and local_file -> cached
    // url -> remote, not cached, cache if setting active
    // local_file -> uploaded file, always serve
    // neither -> should not happen, just discard
    pub url: Option<String>,
    pub local_file: Option<FileIdentifier>,

    
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}