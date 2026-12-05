use log::info;
use sea_orm::{EntityTrait, IntoActiveModel, Set, TransactionTrait};
use crate::database::errors::MalojaError;
use crate::database::{normalize_for_search, normalize_for_unique};
use crate::database::repository::MalojaDB;
use crate::entity::{Artist, MetaKey};

impl MalojaDB {
    pub async fn normalize_entities(&self) -> Result<u32, MalojaError> {
        let txn = self.connection.begin().await?;
        let mut updated = 0;

        let mut update_artists = vec![];
        for artist in Artist::find().all(&txn).await? {
            let fresh_normalization = normalize_for_unique(&artist.name);
            let fresh_normalization_search = normalize_for_search(&artist.name);
            if artist.name_normalized != fresh_normalization || artist.name_normalized_search != fresh_normalization_search {
                let mut am = artist.into_active_model();
                am.name_normalized = Set(fresh_normalization);
                am.name_normalized_search = Set(fresh_normalization_search);
                update_artists.push(am);
            }
        }
        info!("Re-normalizing {} artists...", update_artists.len());
        // do we really need to do this one by one with update?
        for a in update_artists {
            Artist::update(a).exec(&txn).await?;
            updated += 1;
        }

        // always set new version in same txn!
        // this will consume and commit it
        self.set_meta_key(txn, MetaKey::NormalizationVersion).await?;

        Ok(updated)
    }
}