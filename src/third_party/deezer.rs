use crate::database::errors::MalojaError;
use crate::third_party::{CanFetchAlbumArtwork, CanFetchArtistArtwork, LoadedThirdParty};
use reqwest::Client;
use sea_orm::prelude::async_trait::async_trait;
use serde::Deserialize;
use url::Url;

#[derive(Clone)]
pub struct Deezer {
    base_url: Url,
    client: Client,
}

impl Deezer {
    pub fn new(url: Url, client: &Client) -> Self {
        Self { base_url: url, client: client.clone() }
    }
}

#[async_trait]
impl LoadedThirdParty for Deezer {
    fn as_artist_artwork_fetcher(&self) -> Option<Box<dyn CanFetchArtistArtwork>> {
        Some(Box::new(self.clone()))
    }

    fn as_album_artwork_fetcher(&self) -> Option<Box<dyn CanFetchAlbumArtwork>> {
        Some(Box::new(self.clone()))
    }

    fn identifier(&self) -> String {
        format!("DeezerAPI: {}", self.base_url)
    }
}

#[async_trait]
impl CanFetchAlbumArtwork for Deezer {
    async fn fetch_album_artwork(
        &self,
        album_title: &String,
        album_artists: &Vec<String>,
    ) -> Result<Option<Url>, MalojaError> {
        let url = self.base_url.join("search/album").unwrap();
        let response = self
            .client
            .get(url)
            .query(&[
                // the advanced search with album:"" artist:"" returns worse results
                ("q", format!("{} {}", album_title, album_artists.join(" "))),
            ])
            .send()
            .await?;

        let result: DeezerSearchResponse<DeezerAlbum> = response.json().await?;
        match result.data.first() {
            Some(first) => Ok(first.image()),
            None => Ok(None),
        }
    }
}

#[async_trait]
impl CanFetchArtistArtwork for Deezer {
    async fn fetch_artist_artwork(&self, artist_name: &String) -> Result<Option<Url>, MalojaError> {
        let url = self.base_url.join("search/artist").unwrap();
        let response =
            self.client.get(url).query(&[("q", format!("{}", artist_name))]).send().await?;

        let result: DeezerSearchResponse<DeezerArtist> = response.json().await?;
        match result.data.first() {
            Some(first) => Ok(first.image()),
            None => Ok(None),
        }
    }
}

#[derive(Deserialize)]
struct DeezerSearchResponse<T: DeezerEntity> {
    data: Vec<T>,
}

trait DeezerEntity {
    fn image(&self) -> Option<Url>;
}

#[derive(Deserialize)]
struct DeezerArtist {
    id: u32,
    name: String,
    picture_medium: Url,
    picture_big: Url,
}
impl DeezerEntity for DeezerArtist {
    fn image(&self) -> Option<Url> {
        Some(self.picture_big.clone())
    }
}

#[derive(Deserialize)]
struct DeezerAlbum {
    id: u32,
    title: String,
    cover_medium: Url,
    cover_big: Url,
}
impl DeezerEntity for DeezerAlbum {
    fn image(&self) -> Option<Url> {
        Some(self.cover_big.clone())
    }
}
