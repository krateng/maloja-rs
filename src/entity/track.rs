use super::{
    Album, AlbumRead, AlbumWrite, Artist, ArtistReadContext, ArtistWrite, ArtistWriteContext,
    ArtworkActiveModel, ArtworkColumn, EntityWithArtwork, Scrobble, TrackArtist,
    TrackArtistRelation,
};
use crate::database::errors::MalojaError;
use crate::database::normalize::normalize_for_unique;
use sea_orm::Set;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

#[derive(Eq, PartialEq, Hash, Debug, Clone, DeriveEntityModel, Serialize)]
#[sea_orm(table_name = "music_tracks")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: u32,

    /// Canonical track title. Should be unique for the combination of artists
    pub title: String,

    /// Normalized track title for the database
    #[serde(skip_serializing, skip_deserializing)]
    pub title_normalized: String,

    #[serde(skip_serializing, skip_deserializing)]
    pub title_normalized_search: String,

    /// Duration of the full track in seconds
    pub track_length: Option<u32>,

    /// ID of the canonical album release that contains this track
    pub album_id: Option<u32>,

    #[sea_orm(unique)]
    pub mbid: Option<String>,

    #[sea_orm(unique)]
    pub spotify_id: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(has_many = "super::scrobble::Entity")]
    Scrobble,
    #[sea_orm(
        belongs_to = "super::album::Entity",
        from = "Column::AlbumId",
        to = "super::album::Column::Id"
    )]
    Album,
    #[sea_orm(has_many = "super::track_artist::Entity")]
    TrackArtist,
}

#[rustfmt::skip]
impl Related<Album> for Entity {
    fn to() -> RelationDef { Relation::Album.def() }
}

#[rustfmt::skip]
impl Related<Scrobble> for Entity {
    fn to() -> RelationDef { Relation::Scrobble.def() }
}

#[rustfmt::skip]
impl Related<Artist> for Entity {
    fn to() -> RelationDef { TrackArtistRelation::Artist.def() }
    fn via() -> Option<RelationDef> { Some(TrackArtistRelation::Track.def().rev()) }
}

// extra relation to the n-to-m-connector-entity since that now contains data
#[rustfmt::skip]
impl Related<TrackArtist> for Entity {
    fn to() -> RelationDef { Relation::TrackArtist.def() }
}

impl EntityWithArtwork for Entity {
    const ARTWORK_COLUMN: ArtworkColumn = ArtworkColumn::TrackId;
    const INFO_URL: &str = "/track/";
    const ARTWORK_ACTIVE_MODEL_CLAIMER: fn(ArtworkActiveModel, u32) -> ArtworkActiveModel =
        |m, x| ArtworkActiveModel { track_id: Set(Some(x)), ..m };
    const PLACEHOLDER_PATH: &str = "/placeholder/track.svg";
}

impl ActiveModelBehavior for ActiveModel {}

/// Representation of a track with the information that can be supplied from the outside.
/// Used for creating or patching a track, or to identify a track within another entity which could
/// exist or should be newly created
#[derive(Clone, Eq, Hash, PartialEq, Debug, Serialize, Deserialize)]
pub struct TrackWrite {
    pub id: Option<u32>,
    pub title: Option<String>,
    pub artists: Option<Vec<ArtistWriteContext>>,
    pub track_length: Option<u32>,
    pub album: Option<AlbumWrite>,
    pub mbid: Option<String>,
    pub spotify_id: Option<String>,
}

/// Representation of a track as it should be shown to the outside, for example in the API.
#[derive(Clone, Eq, Hash, PartialEq, Debug, Serialize)]
pub struct TrackRead {
    pub id: u32,
    pub title: String,
    pub artists: Vec<ArtistReadContext>,
    pub album: Option<AlbumRead>,
    pub track_length: Option<u32>,
}

#[derive(PartialEq, Eq, Hash, Clone)]
pub(crate) enum UniqueTrack {
    ById(u32),
    ByInfo { normalized_title: String, artist_ids: BTreeSet<u32> },
}

impl TrackWrite {
    pub(crate) fn unique(
        &self,
        map: &HashMap<ArtistWrite, u32>,
    ) -> Result<UniqueTrack, MalojaError> {
        match self.id {
            Some(id) => Ok(UniqueTrack::ById(id)),
            None => {
                if let Some(title) = self.title.as_ref() {
                    let artist_ids: Vec<u32> = self
                        .artists
                        .clone()
                        .unwrap_or_else(Vec::new)
                        .iter()
                        .map(|a| {
                            map.get(&a.clone().into_artist_write())
                                .ok_or_else(|| MalojaError::InternalError {
                                    message:
                                        "Map provided to resolve Artist IDs did not contain entry"
                                            .to_string(),
                                })
                                .map(|x| x.to_owned())
                        })
                        .collect::<Result<_, _>>()?;
                    Ok(UniqueTrack::ByInfo {
                        normalized_title: normalize_for_unique(title),
                        artist_ids: artist_ids.into_iter().collect(),
                    })
                } else {
                    Err(MalojaError::MissingField { field: "title".parse().unwrap() })
                }
            }
        }
    }
}
