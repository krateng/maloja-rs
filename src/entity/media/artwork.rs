use crate::entity::media::FileIdentifier;
use crate::entity::{Album, Artist, ThirdParty, Track};
use sea_orm::entity::prelude::*;
use sea_orm::{ActiveModelBehavior, DeriveEntityModel, DeriveRelation, EnumIter};
use serde::Serialize;

#[derive(Eq, PartialEq, Hash, Debug, Clone, DeriveEntityModel, Serialize)]
#[sea_orm(table_name = "media_artwork")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: u32,

    // TODO: https://github.com/SeaQL/sea-orm/issues/3258
    // 1 if local
    #[sea_orm(unique_key = "artist_per_source")]
    #[sea_orm(unique_key = "album_per_source")]
    #[sea_orm(unique_key = "track_per_source")]
    pub source_id: u32,

    #[sea_orm(unique_key = "artist_per_source")]
    pub artist_id: Option<u32>,
    #[sea_orm(unique_key = "album_per_source")]
    pub album_id: Option<u32>,
    #[sea_orm(unique_key = "track_per_source")]
    pub track_id: Option<u32>,

    // local file: should always have local_file and no url
    // other providers:
    // url: none if negative result (does not exist)
    // local_file: if cached
    pub url: Option<String>,
    pub local_file: Option<FileIdentifier>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::super::thirdparty::server::Entity",
        from = "Column::SourceId",
        to = "super::super::thirdparty::server::Column::Id"
    )]
    Source,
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
    Track,
}

#[rustfmt::skip]
impl Related<ThirdParty> for Entity {
    fn to() -> RelationDef { Relation::Source.def() }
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
