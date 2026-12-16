use crate::AppState;
use crate::database::errors::MalojaError;
use crate::database::repository::auth::auth_check::ImageUploadPermit;
use crate::entity::{EntityWithArtwork, EntityWithArtworkVariant, FileIdentifier};
use crate::images_worker::ImageFetchJob;
use crate::third_party::{
    get_album_artwork_fetchers, get_artist_artwork_fetchers, get_track_artwork_fetchers,
};
use axum::body::Bytes;
use image::codecs::avif::AvifEncoder;
use image::imageops::FilterType;
use image::{ImageReader, Limits};
use itertools::Itertools;
use log::{debug, warn};
use reqwest::StatusCode;
use std::fs::{remove_file, write};
use std::io::Cursor;
use url::Url;

pub async fn get_artwork_for_entity<T: EntityWithArtwork>(
    entity_id: u32,
    state: &AppState,
) -> Result<Option<u32>, MalojaError> {
    let best_id = state.db.get_artwork_for_entity::<T>(entity_id).await?;
    // if we dont get smth useful here, we start looking for it
    if let (Some(queue), None) = (state.queue.clone(), best_id) {
        let artworks = state.db.get_all_artworks_for_entity::<T>(entity_id).await?;
        // for all sources we have that dont have an entry here, queue a job
        // later we can queue jobs for none-cached sources too, with expiry logic etc
        let fetchers: Vec<u32> = match T::VARIANT {
            EntityWithArtworkVariant::Album => {
                get_album_artwork_fetchers(state).await?.keys().cloned().collect()
            }
            EntityWithArtworkVariant::Artist => {
                get_artist_artwork_fetchers(state).await?.keys().cloned().collect()
            }
            EntityWithArtworkVariant::Track => {
                get_track_artwork_fetchers(state).await?.keys().cloned().collect()
            }
        };
        for id in fetchers {
            if !artworks.iter().map(|a| a.source_id).contains(&id) {
                debug!("Enqueuing new fetch job for {} {} on {}", T::VARIANT, entity_id, id);
                queue.enqueue(ImageFetchJob { source_id: id, entity_kind: T::VARIANT, entity_id });
            }
        }
    }
    Ok(best_id)
}

pub async fn set_local_file<T: EntityWithArtwork>(
    state: &AppState,
    entity_id: u32,
    image: Bytes,
    permit: &ImageUploadPermit,
) -> Result<(), MalojaError> {
    let normalized = normalize(&image, 400)?;

    // write file to disk
    let identifier = FileIdentifier::new();
    let filename = identifier.to_filename();
    let target = state.folders.get_subfolders().local_images.join(filename);
    write(&target, &normalized)?;

    // create new DB entry
    let res = state.db.set_new_local_artwork_for_entity::<T>(entity_id, identifier, permit).await?;

    // purge previous local files
    delete_files(res.deleted, true, state).await?;

    Ok(())
}

pub async fn set_remote_file<T: EntityWithArtwork>(
    state: &AppState,
    entity_id: u32,
    url: Option<Url>,
    source_id: u32,
) -> Result<(), MalojaError> {
    if state.config.cache_remote_images
        && let Some(url) = url.clone()
    {
        debug!("Fetching {} for caching...", &url);
        // this is just to have a client for this service in case there hasnt been one setup
        let _ =
            state.db.get_thirdparty_server(source_id, Some(state.client_registry.clone())).await?;
        let client = state.client_registry.get(source_id).await.expect("Just set it up");
        let response = client.get(url.clone())?.send().await?;
        let identifier = FileIdentifier::new();
        let filename = identifier.to_filename();
        let target = state.folders.get_subfolders().cached_images.join(filename);
        if response.status() == StatusCode::OK
            && let Ok(img) = response.bytes().await
        {
            let normalized = normalize(&img, 400)?;
            write(&target, &normalized)?;
            let _res = state
                .db
                .set_new_remote_artwork_for_entity::<T>(
                    entity_id,
                    source_id,
                    Some(identifier),
                    Some(url),
                )
                .await?;
            return Ok(());
        }
    }

    // if no caching or failed
    let res =
        state.db.set_new_remote_artwork_for_entity::<T>(entity_id, source_id, None, url).await?;

    delete_files(res.deleted, false, state).await?;

    Ok(())
}

async fn delete_files(
    files: Vec<FileIdentifier>,
    local: bool,
    state: &AppState,
) -> Result<(), MalojaError> {
    let image_folder = state.folders.get_subfolders();
    let target_folder = match local {
        true => image_folder.local_images,
        false => image_folder.cached_images,
    };
    for deleted_id in files {
        let to_purge = target_folder.join(deleted_id.to_filename());
        remove_file(&to_purge).unwrap_or_else(|e| {
            warn!("Failed to remove file {:?}: {:?}", to_purge, e);
        });
    }
    Ok(())
}

fn normalize(input: &[u8], size: u32) -> Result<Vec<u8>, image::ImageError> {
    let mut reader = ImageReader::new(Cursor::new(input)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8_000);
    limits.max_image_height = Some(8_000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);

    let img = reader.decode()?;
    // crop
    let square = img.resize_to_fill(size, size, FilterType::Lanczos3);
    // convert
    let mut out = Vec::new();
    square.to_rgba8().write_with_encoder(AvifEncoder::new_with_speed_quality(&mut out, 4, 75))?;
    Ok(out)
}
