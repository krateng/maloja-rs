use crate::entity::media::FileIdentifier;
use sea_orm::entity::prelude::*;
use sea_orm::{ActiveModelBehavior, DeriveEntityModel, DeriveRelation, EnumIter};
use serde::Serialize;
use crate::entity::{Album, Artist, Track};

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
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::super::artist::Entity",
        from = "Column::ArtistId",
        to = "super::super::artist::Column::Id"
    )]
    Artist,
    #[sea_orm(
        belongs_to = "super::super::album::Entity",
        from = "Column::AlbumId",
        to = "super::super::album::Column::Id"
    )]
    Album,
    #[sea_orm(
        belongs_to = "super::super::track::Entity",
        from = "Column::TrackId",
        to = "super::super::track::Column::Id"
    )]
    Track
}

#[rustfmt::skip]
impl Related<Artist> for Entity {
    fn to() -> RelationDef {  Relation::Artist.def() }
}

#[rustfmt::skip]
impl Related<Album> for Entity {
    fn to() -> RelationDef {  Relation::Album.def() }
}

#[rustfmt::skip]
impl Related<Track> for Entity {
    fn to() -> RelationDef {  Relation::Track.def() }
}

impl ActiveModelBehavior for ActiveModel {}
