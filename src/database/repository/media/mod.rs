//! This should only take care of the DB operations and report comprehensively back so that the
//! image module can take appropriate actions on the actual filesystem

use crate::database::errors::MalojaError;
use crate::database::repository::MalojaDB;
use crate::database::repository::auth::auth_check::ImageUploadPermit;
use crate::entity::{
    Artwork, ArtworkActiveModel, ArtworkColumn, ArtworkModel, EntityWithArtwork,
    EntityWithArtworkVariant, FileIdentifier,
};
use log::debug;
use reqwest::Url;
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, Condition, EntityTrait};
use sea_orm::{ExprTrait, QueryFilter, QueryOrder, Set, TransactionTrait};
use std::str::FromStr;

impl MalojaDB {
    pub async fn resolve_artwork(&self, id: u32) -> Result<ImageResult, MalojaError> {
        let artwork = Artwork::find_by_id(id).one(&self.connection).await?;
        let artwork = artwork.ok_or(MalojaError::EntityNotFound { id })?;
        match artwork.source_id {
            1 => Ok(ImageResult::LocalImage(artwork.local_file.expect("Who meddled with the DB?"))),
            _ => {
                match (artwork.url, artwork.local_file) {
                    (Some(url), None) => Ok(ImageResult::Remote(
                        Url::from_str(&url).expect("Who meddled with the DB"),
                    )),
                    (None, Some(_file_id)) => Err(MalojaError::DatabaseError {
                        // should not happen
                        message: "Cached image has no origin URL".to_string(),
                        sql_err: None,
                    }),
                    (Some(url), Some(file_id)) => Ok(ImageResult::RemoteCached(
                        file_id,
                        Url::from_str(&url).expect("Who meddled with the DB"),
                    )),
                    (None, None) => {
                        // we cached that this didnt exist. who requested this media id?
                        Ok(ImageResult::NonExistenceCached)
                    }
                }
            }
        }
    }

    // which artwork entity should be served for this music entity
    pub async fn get_artwork_for_entity<T: EntityWithArtwork>(
        &self,
        entity_id: u32,
    ) -> Result<Option<u32>, MalojaError> {
        let column = T::ARTWORK_COLUMN;
        let artwork = Artwork::find()
            .filter(column.eq(entity_id))
            // dont return cached non-existence
            .filter(
                Condition::any()
                    .add(ArtworkColumn::Url.is_not_null())
                    .add(ArtworkColumn::LocalFile.is_not_null()),
            )
            // prefer local uploaded
            .order_by_desc(Expr::col(ArtworkColumn::SourceId).eq(1))
            // then prefer cached over still to be fetched
            .order_by_desc(Expr::col(ArtworkColumn::LocalFile).is_not_null())
            .one(&self.connection)
            .await?;

        // expire here already?

        if let Some(artwork) = artwork {
            Ok(Some(artwork.id))
        } else {
            // no entry
            Ok(None)
        }
    }

    pub async fn get_all_artworks_for_entity<T: EntityWithArtwork>(
        &self,
        entity_id: u32,
    ) -> Result<Vec<ArtworkModel>, MalojaError> {
        let column = T::ARTWORK_COLUMN;
        let artworks = Artwork::find()
            .filter(column.eq(entity_id))
            .order_by_desc(Expr::col(ArtworkColumn::SourceId).eq(1))
            .order_by_desc(Expr::col(ArtworkColumn::LocalFile).is_not_null())
            .all(&self.connection)
            .await?;

        Ok(artworks)
    }

    async fn set_new_artwork_for_entity<T: EntityWithArtwork>(
        &self,
        entity_id: u32,
        source_id: u32,
        local_file: Option<FileIdentifier>,
        url: Option<Url>,
    ) -> Result<InsertAndDeleteResult, MalojaError> {
        let column = T::ARTWORK_COLUMN;
        let mut active_model = ArtworkActiveModel {
            id: Default::default(),
            source_id: Set(source_id),
            artist_id: Default::default(),
            album_id: Default::default(),
            track_id: Default::default(),
            url: Set(url.map(String::from)),
            local_file: Set(local_file),
        };
        match T::VARIANT {
            EntityWithArtworkVariant::Artist => {
                active_model.artist_id = Set(Some(entity_id));
            }
            EntityWithArtworkVariant::Track => {
                active_model.track_id = Set(Some(entity_id));
            }
            EntityWithArtworkVariant::Album => {
                active_model.album_id = Set(Some(entity_id));
            }
        }

        let txn = self.connection.begin().await?;
        // should be only one for that combination
        let deleted = Artwork::delete_many()
            .filter(column.eq(entity_id))
            .filter(ArtworkColumn::SourceId.eq(source_id))
            .exec_with_returning(&txn)
            .await?;
        debug!(
            "Deleted {} previous image entries for entity {}, source {}",
            deleted.len(),
            entity_id,
            source_id
        );

        let new_id = Artwork::insert(active_model).exec(&txn).await?.last_insert_id;
        txn.commit().await?;

        Ok(InsertAndDeleteResult {
            inserted: new_id,
            deleted: deleted.into_iter().filter_map(|x| x.local_file).collect(),
        })
    }

    pub async fn set_new_local_artwork_for_entity<T: EntityWithArtwork>(
        &self,
        entity_id: u32,
        file_identifier: FileIdentifier,
        _permit: &ImageUploadPermit,
    ) -> Result<InsertAndDeleteResult, MalojaError> {
        self.set_new_artwork_for_entity::<T>(entity_id, 1, Some(file_identifier), None).await
    }

    pub async fn set_new_remote_artwork_for_entity<T: EntityWithArtwork>(
        &self,
        entity_id: u32,
        source_id: u32,
        file_identifier: Option<FileIdentifier>,
        url: Option<Url>, // option because we can also set negative result
    ) -> Result<InsertAndDeleteResult, MalojaError> {
        self.set_new_artwork_for_entity::<T>(entity_id, source_id, file_identifier, url).await
    }
}

pub enum ImageResult {
    LocalImage(FileIdentifier),
    RemoteCached(FileIdentifier, Url),
    Remote(Url),
    NonExistenceCached,
}

// Inserted media ID as well as file identifiers whose media entity has been deleted
pub struct InsertAndDeleteResult {
    pub inserted: u32,
    pub deleted: Vec<FileIdentifier>,
}
