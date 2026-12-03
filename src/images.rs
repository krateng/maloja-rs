use crate::AppState;
use crate::database::errors::MalojaError;
use crate::database::repository::auth::auth_check::ImageUploadPermit;
use crate::entity::{EntityWithArtwork, FileIdentifier};
use axum::body::Bytes;
use image::codecs::avif::AvifEncoder;
use image::imageops::FilterType;
use image::{ImageReader, Limits};
use log::warn;
use std::fs::{remove_file, write};
use std::io::Cursor;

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
    let res = state.db.set_new_artwork_for_entity::<T>(entity_id, identifier, permit).await?;

    // purge previous local files
    for deleted_id in res.deleted {
        let to_purge = state.folders.get_subfolders().local_images.join(deleted_id.to_filename());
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
