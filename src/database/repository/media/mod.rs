use crate::database::errors::MalojaError;
use crate::database::repository::MalojaDB;
use crate::database::repository::auth::auth_check::ImageUploadPermit;
use crate::entity::{
    Artwork, ArtworkActiveModel, ArtworkColumn, ArtworkModel, EntityWithArtwork, FileIdentifier,
};
use log::debug;
use reqwest::Url;
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, EntityTrait};
use sea_orm::{ExprTrait, QueryFilter, QueryOrder, Set, TransactionTrait};
use std::str::FromStr;

impl MalojaDB {
    pub async fn resolve_artwork(&self, id: u32) -> Result<ImageResult, MalojaError> {
        let artwork = Artwork::find_by_id(id).one(&self.connection).await?;
        let artwork = artwork.ok_or(MalojaError::EntityNotFound { id })?;
        // todo: expire?
        match (artwork.url, artwork.local_file) {
            (Some(url), None) => {
                Ok(ImageResult::Remote(Url::from_str(&url).expect("Who meddled with the DB")))
            }
            (None, Some(file_id)) => Ok(ImageResult::LocalImage(file_id)),
            (Some(url), Some(file_id)) => Ok(ImageResult::RemoteCached(
                file_id,
                Url::from_str(&url).expect("Who meddled with the DB"),
            )),
            (None, None) => {
                // todo: delete row
                Err(MalojaError::DatabaseError { message: "Invalid artwork entry".to_string() })
            }
        }
        // todo negative result cached, placeholder?
    }

    // which artwork entity should be served for this music entity
    pub async fn get_artwork_for_entity<T: EntityWithArtwork>(
        &self,
        entity_id: u32,
    ) -> Result<Option<u32>, MalojaError> {
        let column = T::ARTWORK_COLUMN;
        let artwork = Artwork::find()
            .filter(column.eq(entity_id))
            // prefer no url, meaning local uploaded
            .order_by_desc(Expr::col(ArtworkColumn::Url).is_null())
            // then prefer path set (means cached with url, otherwise always set anyway)
            .order_by_desc(Expr::col(ArtworkColumn::LocalFile).is_not_null())
            .one(&self.connection)
            .await?;

        // expire here already?

        if let Some(artwork) = artwork {
            Ok(Some(artwork.id))
        } else {
            // no entry at all, fetch new, we have time here
            // todo
            Ok(None)
        }
    }

    pub async fn set_new_artwork_for_entity<T: EntityWithArtwork>(
        &self,
        entity_id: u32,
        file_identifier: FileIdentifier,
        permit: &ImageUploadPermit,
    ) -> Result<InsertAndDeleteResult, MalojaError> {
        let column = T::ARTWORK_COLUMN;
        let mut active_model = ArtworkActiveModel {
            id: Default::default(),
            artist_id: Default::default(),
            album_id: Default::default(),
            track_id: Default::default(),
            url: Set(None),
            local_file: Set(Some(file_identifier)),
        };
        // ok this abstraction is getting a bit silly
        active_model = T::ARTWORK_ACTIVE_MODEL_CLAIMER(active_model, entity_id);

        let txn = self.connection.begin().await?;
        let deleted = Artwork::delete_many()
            // fetch local entry - should be only one but maybe we need to clean up
            .filter(column.eq(entity_id))
            .filter(ArtworkColumn::Url.is_null())
            .exec_with_returning(&txn)
            .await?;
        debug!("Deleted {} previous local image entries for entity {}", deleted.len(), entity_id);

        let new_id = Artwork::insert(active_model).exec(&txn).await?.last_insert_id;

        txn.commit().await?;

        Ok(InsertAndDeleteResult {
            inserted: new_id,
            deleted: deleted.into_iter().filter_map(|x| x.local_file).collect(),
        })
    }
}

pub enum ImageResult {
    LocalImage(FileIdentifier),
    RemoteCached(FileIdentifier, Url),
    Remote(Url),
    Placeholder,
}

pub struct InsertAndDeleteResult {
    pub inserted: u32,
    pub deleted: Vec<FileIdentifier>,
}
