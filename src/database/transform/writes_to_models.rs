use crate::database::normalize::{normalize_for_search, normalize_for_unique};
use crate::entity::{
    AlbumActiveModel, AlbumWrite, ArtistActiveModel, ArtistWrite, ScrobbleActiveModel,
    ScrobbleWrite, TrackActiveModel, TrackWrite,
};
use sea_orm::{NotSet, Set};
use std::time::{SystemTime, UNIX_EPOCH};

// these for now assume POST. we deal with PATCH operations later
// this means none can just become Set(none), no further logic needed
pub fn artist_write_to_model(artist: ArtistWrite) -> ArtistActiveModel {
    let name = artist.name.expect("Cannot save artist without name.");
    ArtistActiveModel {
        id: NotSet,
        name: Set(name.clone()),
        name_normalized: Set(normalize_for_unique(&name)),
        name_normalized_search: Set(normalize_for_search(&name)),
        mbid: Set(artist.mbid),
        spotify_id: Set(artist.spotify_id),
        parent_artist_id: NotSet,
    }
}

pub fn track_write_to_model(track: TrackWrite) -> TrackActiveModel {
    let title = track.title.expect("Cannot save track without title.");
    TrackActiveModel {
        id: NotSet,
        title: Set(title.clone()),
        title_normalized: Set(normalize_for_unique(&title)),
        title_normalized_search: Set(normalize_for_search(&title)),
        track_length: Set(track.track_length),
        album_id: NotSet, // relations are handled outside of this
        mbid: Set(track.mbid),
        spotify_id: Set(track.spotify_id),
    }
}

pub fn album_write_to_model(album: AlbumWrite) -> AlbumActiveModel {
    let title = album.album_title.expect("Cannot save album without title.");
    AlbumActiveModel {
        id: NotSet,
        album_title: Set(title.clone()),
        album_title_normalized: Set(normalize_for_unique(&title)),
        album_title_normalized_search: Set(normalize_for_search(&title)),
        mbid: Set(album.mbid),
        spotify_id: Set(album.spotify_id),
    }
}

pub fn scrobble_write_to_model(scrobble: ScrobbleWrite) -> ScrobbleActiveModel {
    ScrobbleActiveModel {
        timestamp: Set(scrobble.timestamp.unwrap_or_else(|| {
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64
        })),
        track_id: NotSet,
        raw_scrobble: Set("{}".parse().unwrap()), //TODO
        listen_duration: Set(scrobble.listen_duration),
        origin_client_id: NotSet,
    }
}
