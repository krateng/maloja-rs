use sea_orm::{ExprTrait, QueryFilter, QueryOrder};
use std::marker::PhantomData;
use std::str::FromStr;
use reqwest::Url;
use sea_orm::{ColumnTrait, EntityTrait};
use sea_orm::sea_query::Expr;
use crate::database::errors::MalojaError;
use crate::database::repository::MalojaDB;
use crate::entity::{Artwork, ArtworkColumn, ArtworkModel, EntityWithArtwork, FileIdentifier};

impl MalojaDB {
    pub async fn resolve_artwork(&self, id: u32) -> Result<ImageResult, MalojaError> {
        let artwork = Artwork::find_by_id(id).one(&self.connection).await?;
        let artwork = artwork.ok_or(MalojaError::EntityNotFound { id })?;
        // todo: expire?
        match (artwork.url, artwork.local_file) {
            (Some(url), None) => Ok(ImageResult::Remote(Url::from_str(&url).expect("Who meddled with the DB"))),
            (None, Some(file_id)) => Ok(ImageResult::LocalImage(file_id)),
            (Some(url), Some(file_id)) => Ok(ImageResult::RemoteCached(file_id, Url::from_str(&url).expect("Who meddled with the DB"))),
            (None, None) => {
                // todo: delete row
                Err(MalojaError::DatabaseError { message: "Invalid artwork entry".to_string() })
            },
        }
        // todo negative result cached, placeholder?

    }

    // which artwork entity should be served for this music entity
    pub async fn get_artwork_for_entity<T: EntityWithArtwork>(&self, entity_id: u32) -> Result<u32, MalojaError> {
        let column = T::ARTWORK_COLUMN;
        let artwork = Artwork::find()
            .filter(column.eq(entity_id))
            // prefer no url, meaning local uploaded
            .order_by_desc(Expr::col(ArtworkColumn::Url).is_null())
            // then prefer path set (means cached with url, otherwise always set anyway)
            .order_by_desc(Expr::col(ArtworkColumn::LocalFile).is_not_null())
            .one(&self.connection).await?;

        // expire here already?

        if let Some(artwork) = artwork {
            Ok(artwork.id)
        }
        else {
            // no entry at all, fetch new, we have time here
            todo!()
        }
    }
}

pub enum ImageResult {
    LocalImage(FileIdentifier),
    RemoteCached(FileIdentifier, Url),
    Remote(Url),
    Placeholder,
}