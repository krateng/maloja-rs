use crate::database::errors::MalojaError;
use crate::database::normalize::normalize_for_search;
use crate::database::repository::MalojaDB;
use crate::entity::{
    Album, AlbumColumn, AlbumRead, Artist, ArtistColumn, ArtistRead, Track, TrackColumn, TrackRead,
};
use sea_orm::prelude::Expr;
use sea_orm::sea_query::Func;
use sea_orm::{ColumnTrait, EntityTrait};
use sea_orm::{QueryFilter, QueryOrder};

const RETURN_MAX: usize = 10;

impl MalojaDB {
    pub async fn search_artists(&self, query: &str) -> Result<Vec<ArtistRead>, MalojaError> {
        let query = normalize_for_search(query);
        let result = Artist::find()
            .filter(ArtistColumn::NameNormalizedSearch.contains(&query))
            // full name starts with it
            .order_by_desc(ArtistColumn::NameNormalizedSearch.starts_with(&query))
            // word starts with it
            .order_by_desc(ArtistColumn::NameNormalizedSearch.contains(format!(" {}", &query)))
            // shorter overall means better match
            .order_by_asc(Func::char_length(Expr::col(ArtistColumn::Name)))
            .all(&self.connection)
            .await?;
        let artist_ids = result.into_iter().take(RETURN_MAX).map(|row| row.id).collect::<Vec<_>>();
        let reads_map = &self.resolve_artist_ids(artist_ids.clone()).await?;
        let reads = artist_ids
            .into_iter()
            .map(|id| reads_map.get(&id).unwrap().clone())
            .collect::<Vec<_>>();
        Ok(reads)
    }

    pub async fn search_albums(&self, query: &str) -> Result<Vec<AlbumRead>, MalojaError> {
        let query = normalize_for_search(query);
        let result = Album::find()
            .filter(AlbumColumn::AlbumTitleNormalizedSearch.contains(&query))
            .order_by_desc(AlbumColumn::AlbumTitleNormalizedSearch.starts_with(&query))
            .order_by_desc(AlbumColumn::AlbumTitleNormalizedSearch.contains(format!(" {}", &query)))
            .order_by_asc(Func::char_length(Expr::col(AlbumColumn::AlbumTitle)))
            .all(&self.connection)
            .await?;
        let album_ids = result.into_iter().take(RETURN_MAX).map(|row| row.id).collect::<Vec<_>>();
        let reads_map = &self.resolve_album_ids(album_ids.clone()).await?;
        let reads =
            album_ids.into_iter().map(|id| reads_map.get(&id).unwrap().clone()).collect::<Vec<_>>();
        Ok(reads)
    }

    pub async fn search_tracks(&self, query: &str) -> Result<Vec<TrackRead>, MalojaError> {
        let query = normalize_for_search(query);
        let result = Track::find()
            .filter(TrackColumn::TitleNormalizedSearch.contains(&query))
            .order_by_desc(TrackColumn::TitleNormalizedSearch.starts_with(&query))
            .order_by_desc(TrackColumn::TitleNormalizedSearch.contains(format!(" {}", &query)))
            .order_by_asc(Func::char_length(Expr::col(TrackColumn::Title)))
            .all(&self.connection)
            .await?;
        let track_ids = result.into_iter().take(RETURN_MAX).map(|row| row.id).collect::<Vec<_>>();
        let reads_map = &self.resolve_track_ids(track_ids.clone()).await?;
        let reads =
            track_ids.into_iter().map(|id| reads_map.get(&id).unwrap().clone()).collect::<Vec<_>>();
        Ok(reads)
    }
}
