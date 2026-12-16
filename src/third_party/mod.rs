use crate::AppState;
use crate::database::errors::MalojaError;
use reqwest::Url;
use sea_orm::prelude::async_trait::async_trait;
use std::collections::HashMap;
use tokio::sync::{Mutex, RwLock};
use tokio::time::{Duration, Instant, sleep_until};
use crate::helpers::ExternalClient;

pub mod audiodb;
pub mod deezer;
pub mod musicbrainz;
pub mod opensubsonic;

pub const USER_AGENT: &str = "Maloja Scrobble Server";

#[async_trait]
/// Any Third Party server
/// All needed settings / credentials are checked at the boundaries of converting into a specific
/// capability trait; so only enabled / valid servers will end up being these actual trait objects
pub trait LoadedThirdParty: Send + Sync + 'static {
    fn as_artist_artwork_fetcher(&self) -> Option<Box<dyn CanFetchArtistArtwork>> {
        None
    }
    fn as_album_artwork_fetcher(&self) -> Option<Box<dyn CanFetchAlbumArtwork>> {
        None
    }
    fn as_track_artwork_fetcher(&self) -> Option<Box<dyn CanFetchTrackArtwork>> {
        None
    }

    fn identifier(&self) -> String;
}

#[async_trait]
pub trait CanFetchAlbumArtwork: LoadedThirdParty {
    async fn fetch_album_artwork(
        &self,
        client: ExternalClient,
        album_title: &String,
        album_artists: &Vec<String>,
    ) -> Result<Option<Url>, MalojaError>;
}

#[async_trait]
pub trait CanFetchArtistArtwork: LoadedThirdParty {
    async fn fetch_artist_artwork(
        &self,
        client: ExternalClient,
        artist_name: &String
    ) -> Result<Option<Url>, MalojaError>;
}

#[async_trait]
pub trait CanFetchTrackArtwork: LoadedThirdParty {
    async fn fetch_track_artwork(
        &self,
        client: ExternalClient,
        track_title: &String,
        track_artists: &Vec<String>,
    ) -> Result<Option<Url>, MalojaError>;
}

pub async fn get_album_artwork_fetchers(
    state: &AppState,
) -> Result<HashMap<u32, Box<dyn CanFetchAlbumArtwork>>, MalojaError> {
    let handlers = state.db.get_thirdparty_servers().await?;
    let handlers_album: HashMap<u32, _> = handlers
        .into_iter()
        .filter_map(|(id, handler)| handler.as_album_artwork_fetcher().map(|f| (id, f)))
        .collect();
    Ok(handlers_album)
}
pub async fn get_artist_artwork_fetchers(
    state: &AppState,
) -> Result<HashMap<u32, Box<dyn CanFetchArtistArtwork>>, MalojaError> {
    let handlers = state.db.get_thirdparty_servers().await?;
    let handlers_artist: HashMap<u32, _> = handlers
        .into_iter()
        .filter_map(|(id, handler)| handler.as_artist_artwork_fetcher().map(|f| (id, f)))
        .collect();
    Ok(handlers_artist)
}
pub async fn get_track_artwork_fetchers(
    state: &AppState,
) -> Result<HashMap<u32, Box<dyn CanFetchTrackArtwork>>, MalojaError> {
    let handlers = state.db.get_thirdparty_servers().await?;
    let handlers_track: HashMap<u32, _> = handlers
        .into_iter()
        .filter_map(|(id, handler)| handler.as_track_artwork_fetcher().map(|f| (id, f)))
        .collect();
    Ok(handlers_track)
}
