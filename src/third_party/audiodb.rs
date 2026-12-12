use reqwest::Client;
use reqwest::header::HeaderName;
use sea_orm::prelude::async_trait::async_trait;
use serde::Deserialize;
use url::Url;
use crate::database::errors::MalojaError;
use crate::third_party::listenbrainz::ListenBrainz;
use crate::third_party::{CanFetchAlbumArtwork, CanFetchArtistArtwork, CanFetchTrackArtwork, LoadedThirdParty};

#[derive(Clone)]
pub struct AudioDB {
    base_url: Url,
    client: Client,
    api_key: String,
}

impl AudioDB {
    pub fn new(url: Url, client: &Client, api_key: String) -> Self {
        Self {
            base_url: url,
            client: client.clone(),
            api_key
        }
    }
}

#[async_trait]
impl LoadedThirdParty for AudioDB {
    fn as_artist_artwork_fetcher(&self) -> Option<Box<dyn CanFetchArtistArtwork>> { Some(Box::new(self.clone())) }

    fn identifier(&self) -> String { format!("AudioDB: {}", self.base_url) }
}

#[async_trait]
impl CanFetchArtistArtwork for AudioDB {
    async fn fetch_artist_artwork(&self, artist_name: &String) -> Result<Option<Url>, MalojaError> {
        let response = self.client
            .get(self.base_url
                .join(&format!("json/{}/search.php", &self.api_key))
                .unwrap()
            )
            .query(&[
                ("s", artist_name),
            ])
            .send().await?;

        let result: AudioDBResponse = response.json().await?;
        if let Some(artists) = result.artists && let Some(artist) = artists.first() {
            Ok(Some(artist.str_artist_thumb.parse().unwrap()))
        }
        else {
            Ok(None)
        }
    }
}

#[derive(Deserialize)]
struct AudioDBResponse {
    artists: Option<Vec<AudioDBArtist>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AudioDBArtist {
    str_artist: String,
    str_artist_thumb: String,
}