use crate::database::errors::MalojaError;
use crate::database::repository::MalojaDB;
use crate::database::normalize::{normalize_for_search, normalize_for_unique};
use crate::entity::{Album, Artist, MetaKey, Track};
use log::info;
use sea_orm::{EntityTrait, IntoActiveModel, Set, TransactionTrait};

impl MalojaDB {
    pub async fn normalize_entities(&self) -> Result<u32, MalojaError> {
        let txn = self.connection.begin().await?;
        let mut updated = 0;

        let mut update_artists = vec![];
        for artist in Artist::find().all(&txn).await? {
            let fresh_norm = normalize_for_unique(&artist.name);
            let fresh_norm_search = normalize_for_search(&artist.name);
            let in_sync = artist.name_normalized == fresh_norm;
            let in_sync_search = artist.name_normalized_search == fresh_norm_search;
            if !(in_sync && in_sync_search) {
                let mut am = artist.into_active_model();
                am.name_normalized = Set(fresh_norm);
                am.name_normalized_search = Set(fresh_norm_search);
                update_artists.push(am);
            }
        }

        let mut update_albums = vec![];
        for album in Album::find().all(&txn).await? {
            let fresh_norm = normalize_for_unique(&album.album_title);
            let fresh_norm_search = normalize_for_search(&album.album_title);
            let in_sync = album.album_title_normalized == fresh_norm;
            let in_sync_search = album.album_title_normalized_search == fresh_norm_search;
            if !(in_sync && in_sync_search) {
                let mut am = album.into_active_model();
                am.album_title_normalized = Set(fresh_norm);
                am.album_title_normalized_search = Set(fresh_norm_search);
                update_albums.push(am);
            }
        }

        let mut update_tracks = vec![];
        for track in Track::find().all(&txn).await? {
            let fresh_norm = normalize_for_unique(&track.title);
            let fresh_norm_search = normalize_for_search(&track.title);
            let in_sync = track.title_normalized == fresh_norm;
            let in_sync_search = track.title_normalized_search == fresh_norm_search;
            if !(in_sync && in_sync_search) {
                let mut am = track.into_active_model();
                am.title_normalized = Set(fresh_norm);
                am.title_normalized_search = Set(fresh_norm_search);
                update_tracks.push(am);
            }
        }

        if !update_artists.is_empty() {
            info!("Re-normalizing {} artists...", update_artists.len());
            // do we really need to do this one by one with update?
            for a in update_artists {
                Artist::update(a).exec(&txn).await?;
                updated += 1;
            }
        }

        if !update_albums.is_empty() {
            info!("Re-normalizing {} albums...", update_albums.len());
            for a in update_albums {
                Album::update(a).exec(&txn).await?;
                updated += 1;
            }
        }

        if !update_tracks.is_empty() {
            info!("Re-normalizing {} tracks...", update_tracks.len());
            for a in update_tracks {
                Track::update(a).exec(&txn).await?;
                updated += 1;
            }
        }

        // always set new version in same txn!
        // this will consume and commit it
        self.set_meta_key(txn, MetaKey::NormalizationVersion).await?;

        Ok(updated)
    }
}
