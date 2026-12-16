use crate::database::errors::MalojaError;
use crate::helpers::ExternalClient;
use crate::third_party::{
    CanFetchAlbumArtwork, CanFetchArtistArtwork, LoadedThirdParty, USER_AGENT,
};
use reqwest::RequestBuilder;
use sea_orm::prelude::async_trait::async_trait;
use serde::Deserialize;
use url::Url;

#[derive(Clone)]
pub struct OpenSubsonic {
    base_url: Url,
    api_key: String,
}

impl OpenSubsonic {
    pub fn new(url: Url, api_key: String) -> Self {
        Self { base_url: url, api_key }
    }

    fn get(&self, client: ExternalClient, endpoint: &str) -> Result<RequestBuilder, MalojaError> {
        let url = self.base_url.join(endpoint).expect("what");
        let req_builder = client.get(url)?.query(&[
            ("v", "1"),
            ("c", USER_AGENT),
            ("f", "json"),
            ("apiKey", &self.api_key),
        ]);
        Ok(req_builder)
    }
}

#[async_trait]
impl LoadedThirdParty for OpenSubsonic {
    fn as_artist_artwork_fetcher(&self) -> Option<Box<dyn CanFetchArtistArtwork>> {
        Some(Box::new(self.clone()))
    }

    fn as_album_artwork_fetcher(&self) -> Option<Box<dyn CanFetchAlbumArtwork>> {
        Some(Box::new(self.clone()))
    }

    fn identifier(&self) -> String {
        format!("OpenSubsonic: {}", self.base_url)
    }
}

#[async_trait]
impl CanFetchArtistArtwork for OpenSubsonic {
    async fn fetch_artist_artwork(
        &self,
        client: ExternalClient,
        artist_name: &String,
    ) -> Result<Option<Url>, MalojaError> {
        let response = self
            .get(client.clone(), "search3")?
            .query(&[
                ("query", artist_name.as_ref()),
                ("artistCount", "1"),
                ("albumCount", "0"),
                ("songCount", "0"),
            ])
            .send()
            .await?;

        let result: OSSearchResponse<OSSearchResultOuter> = response.json().await?;
        if let Some(artist) = result.subsonic_response.search_result_3.artist.first() {
            // apparently artist_image_url is the same here as we would get returned from the
            // getArtistInfo endpoint?
            Ok(Some(artist.artist_image_url.clone()))
        } else {
            Ok(None)
        }
    }
}

#[async_trait]
impl CanFetchAlbumArtwork for OpenSubsonic {
    async fn fetch_album_artwork(
        &self,
        client: ExternalClient,
        album_title: &String,
        album_artists: &Vec<String>,
    ) -> Result<Option<Url>, MalojaError> {
        let query = format!("{} {}", album_title, album_artists.join(","));
        let response = self
            .get(client.clone(), "search3")?
            .query(&[
                ("query", query.as_ref()),
                ("artistCount", "0"),
                ("albumCount", "1"),
                ("songCount", "0"),
            ])
            .send()
            .await?;

        let result: OSSearchResponse<OSSearchResultOuter> = response.json().await?;
        if let Some(album) = result.subsonic_response.search_result_3.album.first() {
            let response =
                self.get(client, "getAlbumInfo")?.query(&[("id", &album.id)]).send().await?;

            let result: OSSearchResponse<OSAlbumInfoOuter> = response.json().await?;
            let info = result.subsonic_response.album_info;

            Ok(Some(info.medium_image_url))
        } else {
            Ok(None)
        }
    }
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "kebab-case")]
struct OSSearchResponse<T: TopLevelOSResponse> {
    subsonic_response: T,
}
trait TopLevelOSResponse {}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct OSSearchResultOuter {
    search_result_3: OSSearchResult,
}
impl TopLevelOSResponse for OSSearchResultOuter {}
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct OSArtistInfoOuter {
    artist_info: OSArtistOrAlbumInfo,
}
impl TopLevelOSResponse for OSArtistInfoOuter {}
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct OSAlbumInfoOuter {
    album_info: OSArtistOrAlbumInfo,
}
impl TopLevelOSResponse for OSAlbumInfoOuter {}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct OSSearchResult {
    #[serde(default)]
    artist: Vec<OSArtist>,
    #[serde(default)]
    album: Vec<OSAlbum>,
    #[serde(default)]
    song: Vec<OSSong>,
}

// coverarts are internal strings that we dont want to use because fetching them via the API gives
// the binary data directly, so we would have to return a sensitive url as result
// the image url returns a share url

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct OSArtist {
    id: String,
    name: String,
    cover_art: String,
    artist_image_url: Url,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct OSAlbum {
    id: String,
    name: String,
    cover_art: String,
}
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct OSSong {
    id: String,
    title: String,
    cover_art: String,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct OSArtistOrAlbumInfo {
    medium_image_url: Url,
}
