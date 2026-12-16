//! Transformations between internal read/write structs and API definitions.
// a lot of boilerplate for what is exactly the same struct, but we want the
// api definitions fixed outside the crate and not use them internally
use crate::database::views::{ChartsEntry, PerformanceEntry, PulseEntry, TopEntry};
use crate::entity::{
    AlbumRead, AlbumWrite, ArtistRead, ArtistReadContext, ArtistWriteContext, ScrobbleRead,
    TrackRead, TrackWrite,
};
use maloja_dto::api::v2::get::{
    Album, Artist, ArtistContext, ChartsEntry as APIChartsEntry,
    PerformanceEntry as APIPerformanceEntry, PulseEntry as APIPulseEntry, Scrobble,
    TopEntry as APITopEntry, Track,
};
use maloja_dto::api::v2::post::{
    EmbeddedAlbumWrite, EmbeddedContextArtistWrite, EmbeddedTrackWrite, ScrobbleWrite,
};

impl From<ScrobbleWrite> for crate::entity::scrobble::ScrobbleWrite {
    fn from(scrobble: ScrobbleWrite) -> Self {
        crate::entity::scrobble::ScrobbleWrite {
            timestamp: scrobble.timestamp,
            track: scrobble.track.into(),
            listen_duration: scrobble.listen_duration,
        }
    }
}

impl From<EmbeddedTrackWrite> for TrackWrite {
    fn from(track: EmbeddedTrackWrite) -> Self {
        TrackWrite {
            id: track.id,
            title: track.title,
            artists: track.artists.map(|va| va.into_iter().map(|a| a.into()).collect()),
            track_length: track.track_length,
            album: track.album.map(|a| a.into()),
            mbid: track.mbid,
            spotify_id: track.spotify_id,
        }
    }
}

impl From<EmbeddedAlbumWrite> for AlbumWrite {
    fn from(album: EmbeddedAlbumWrite) -> Self {
        AlbumWrite {
            id: album.id,
            album_title: album.album_title,
            album_artists: album.album_artists.map(|va| va.into_iter().map(|a| a.into()).collect()),
            mbid: album.mbid,
            spotify_id: album.spotify_id,
        }
    }
}

impl From<EmbeddedContextArtistWrite> for ArtistWriteContext {
    fn from(artist: EmbeddedContextArtistWrite) -> Self {
        ArtistWriteContext {
            id: artist.id,
            name: artist.name,
            alias: artist.alias,
            primary: artist.primary,
            mbid: artist.mbid,
            spotify_id: artist.spotify_id,
        }
    }
}

impl From<ScrobbleRead> for Scrobble {
    fn from(scrobble: ScrobbleRead) -> Self {
        Scrobble {
            timestamp: scrobble.timestamp,
            time_local: scrobble.time_local,
            track: scrobble.track.into(),
        }
    }
}

impl From<TrackRead> for Track {
    fn from(track: TrackRead) -> Self {
        Track {
            id: track.id,
            title: track.title,
            artists: track.artists.into_iter().map(|a| a.into()).collect(),
            album: track.album.map(|a| a.into()),
            track_length: track.track_length,
        }
    }
}

impl From<AlbumRead> for Album {
    fn from(album: AlbumRead) -> Self {
        Album {
            id: album.id,
            album_title: album.album_title,
            album_artists: album.album_artists.into_iter().map(|a| a.into()).collect(),
        }
    }
}

impl From<ArtistReadContext> for ArtistContext {
    fn from(artist: ArtistReadContext) -> Self {
        ArtistContext {
            id: artist.id,
            name: artist.name,
            alias: artist.alias,
            primary: artist.primary,
        }
    }
}

impl From<ArtistRead> for Artist {
    fn from(artist: ArtistRead) -> Self {
        Artist { id: artist.id, name: artist.name }
    }
}

impl<I, O> From<TopEntry<I>> for APITopEntry<O>
where
    O: From<I>,
{
    fn from(value: TopEntry<I>) -> Self {
        APITopEntry {
            time_range: value.time_range.describe_short(),
            entry: value.entry.into(),
            scrobbles: value.scrobbles,
        }
    }
}

impl<I, O> From<ChartsEntry<I>> for APIChartsEntry<O>
where
    O: From<I>,
{
    fn from(value: ChartsEntry<I>) -> Self {
        APIChartsEntry {
            rank: value.rank as u32,
            entry: value.entry.into(),
            scrobbles: value.scrobbles,
        }
    }
}

impl From<PulseEntry> for APIPulseEntry {
    fn from(value: PulseEntry) -> Self {
        APIPulseEntry { time_range: value.time_range.describe_short(), scrobbles: value.scrobbles }
    }
}

impl From<PerformanceEntry> for APIPerformanceEntry {
    fn from(value: PerformanceEntry) -> Self {
        APIPerformanceEntry { time_range: value.time_range.describe_short(), rank: value.rank }
    }
}
