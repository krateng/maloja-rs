use crate::database::errors::MalojaError;
use crate::helpers::ExternalClient;
use crate::third_party::{CanFetchAlbumArtwork, CanFetchTrackArtwork, LoadedThirdParty};
use itertools::Itertools;
use log::debug;
use reqwest::{Response, StatusCode};
use sea_orm::prelude::async_trait::async_trait;
use serde::Deserialize;
use std::time::Duration;
use url::Url;

#[derive(Clone)]
pub struct MusicBrainz {
    url: Url,
}

impl MusicBrainz {
    pub fn new(url: Url) -> Self {
        Self { url }
    }

    async fn make_request(
        &self,
        client: ExternalClient,
        endpoint: Endpoint,
        search_string: String,
    ) -> Result<Response, MalojaError> {
        let url = match endpoint {
            Endpoint::Release => self.url.join("release").expect("Static join"),
            Endpoint::Recording => self.url.join("recording").expect("Static join"),
        };

        let mut attempts = 5;
        while attempts > 0 {
            let response = client
                .get(url.clone())?
                .query(&[("fmt", "json"), ("query", &search_string), ("limit", "1")])
                .send()
                .await?;

            match response.status() {
                StatusCode::SERVICE_UNAVAILABLE => {
                    tokio::time::sleep(Duration::from_secs(6 - attempts)).await;
                    attempts -= 1;
                    continue;
                }
                StatusCode::OK => return Ok(response),
                other => {
                    debug!("{} {}", other, url);
                    debug!("{}", response.text().await?);
                    return Err(MalojaError::ThirdPartyUpstreamError {
                        message: format!("Unhandled Status: {}", other.as_u16()),
                        url: Some(url.clone()),
                    });
                }
            }
        }

        Err(MalojaError::ThirdPartyUpstreamError {
            message: "Still 503 after waiting".to_string(),
            url: Some(url),
        })
    }

    async fn make_coverartarchive_request(
        &self,
        client: ExternalClient,
        mbid: &MBID,
    ) -> Result<Option<Url>, MalojaError> {
        let mut url = Url::parse("https://coverartarchive.org/release/").expect("Static url");
        url = url.join(&mbid.0).unwrap();
        let response = client.get(url.clone())?.query(&[("fmt", "json")]).send().await?;

        match response.status() {
            StatusCode::NOT_FOUND => Ok(None),
            StatusCode::OK => {
                let info: CoverArtArchiveResponse = response.json().await?;
                if let Some(image) = info.images.first()
                    && let Some(thumb) = image.thumbnails.thumb500.clone()
                {
                    Ok(Some(thumb))
                } else {
                    Ok(None)
                }
            }
            other => {
                debug!("{} {}", other, url);
                return Err(MalojaError::ThirdPartyUpstreamError {
                    message: format!("Unhandled Status: {}", other.as_u16()),
                    url: Some(url),
                });
            }
        }
    }
}

#[async_trait]
impl LoadedThirdParty for MusicBrainz {
    fn as_album_artwork_fetcher(&self) -> Option<Box<dyn CanFetchAlbumArtwork>> {
        Some(Box::new(self.clone()))
    }

    fn as_track_artwork_fetcher(&self) -> Option<Box<dyn CanFetchTrackArtwork>> {
        Some(Box::new(self.clone()))
    }

    fn identifier(&self) -> String {
        format!("ListenBrainz: {}", self.url)
    }
}

#[async_trait]
impl CanFetchAlbumArtwork for MusicBrainz {
    async fn fetch_album_artwork(
        &self,
        client: ExternalClient,
        title: &String,
        artists: &Vec<String>,
    ) -> Result<Option<Url>, MalojaError> {
        let artists_string = artists.iter().map(|a| format!("artist:\"{}\"", a)).join(" ");
        let title_string = format!("release:\"{}\"", title);
        let search_string = format!("{} {}", title_string, artists_string);
        let response =
            self.make_request(client.clone(), Endpoint::Release, search_string.clone()).await?;
        let data: ListenBrainzResponseRelease = response.json().await?;

        if let Some(release) = data.releases.first() {
            let url = self.make_coverartarchive_request(client, &release.mbid).await?;
            Ok(url)
        } else {
            Ok(None)
        }
    }
}

#[async_trait]
impl CanFetchTrackArtwork for MusicBrainz {
    async fn fetch_track_artwork(
        &self,
        client: ExternalClient,
        title: &String,
        artists: &Vec<String>,
    ) -> Result<Option<Url>, MalojaError> {
        let artists_string = artists.iter().map(|a| format!("artist:\"{}\"", a)).join(" ");
        let title_string = format!("recording:\"{}\"", title);
        let search_string = format!("{} {}", title_string, artists_string);
        let response =
            self.make_request(client.clone(), Endpoint::Recording, search_string).await?;
        let data: ListenBrainzResponseRecording = response.json().await?;

        if let Some(recording) = data.recordings.first()
            && let Some(release) = recording.releases.first()
        {
            let url = self.make_coverartarchive_request(client, &release.mbid).await?;
            Ok(url)
        } else {
            Ok(None)
        }
    }
}

enum Endpoint {
    Release,
    Recording,
}
#[derive(Deserialize)]
struct ListenBrainzResponseRecording {
    recordings: Vec<ListenBrainzRecording>,
}
#[derive(Deserialize)]
struct ListenBrainzResponseRelease {
    releases: Vec<ListenBrainzRelease>,
}
#[derive(Deserialize)]
// Song
struct ListenBrainzRecording {
    releases: Vec<ListenBrainzRelease>,
}
#[derive(Deserialize)]
// Album
struct ListenBrainzRelease {
    #[serde(rename = "id")]
    mbid: MBID,
}
#[derive(Deserialize, Clone)]
struct MBID(String);

#[derive(Deserialize)]
struct CoverArtArchiveResponse {
    images: Vec<CoverArtArchiveImage>,
}
#[derive(Deserialize)]
struct CoverArtArchiveImage {
    approved: bool,
    image: Url,
    thumbnails: CoverArtArchiveThumbnailMap,
}
#[derive(Deserialize)]
struct CoverArtArchiveThumbnailMap {
    #[serde(rename = "250")]
    thumb250: Option<Url>,
    #[serde(rename = "500")]
    thumb500: Option<Url>,
}
