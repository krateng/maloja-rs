use crate::database::errors::MalojaError;
use crate::database::normalize::NORMALIZATION_VERSION;
use crate::database::repository::MalojaDB;
use crate::entity::{MetaKey, Version, VersionActiveModel};
use sea_orm::{DatabaseTransaction, EntityTrait, IntoActiveModel, Set, TransactionTrait};

impl MalojaDB {
    pub async fn meta_key_outdated(&self, key: MetaKey) -> Result<bool, MalojaError> {
        let db_value = self.get_meta_key(key).await?;
        Ok(db_value != get_current(&key))
    }

    /// Returns the database value of this meta key, also setting it to the current app value if
    /// it's missing
    pub async fn get_meta_key(&self, key: MetaKey) -> Result<u32, MalojaError> {
        let version = Version::find_by_id(key).one(&self.connection).await?;
        if let Some(version) = version {
            Ok(version.value)
        } else {
            let txn = self.connection.begin().await?;
            self.set_meta_key(txn, key).await
        }
    }

    /// Sets the database value of this meta key to the app's current value
    /// Only repo method that takes a txn to work on so we cannot accidentally call it alone
    /// Will also consume and commit the txn
    pub async fn set_meta_key(
        &self,
        txn: DatabaseTransaction,
        key: MetaKey,
    ) -> Result<u32, MalojaError> {
        let value = get_current(&key);
        let version = Version::find_by_id(key).one(&txn).await?;
        match version {
            Some(version) => {
                let mut am = version.into_active_model();
                am.value = Set(value);
                Version::update(am).exec(&txn).await?;
            }
            None => {
                let am = VersionActiveModel { key: Set(key), value: Set(value) };
                Version::insert(am).exec(&txn).await?;
            }
        };
        txn.commit().await?;
        Ok(value)
    }
}

fn get_current(key: &MetaKey) -> u32 {
    match key {
        MetaKey::NormalizationVersion => NORMALIZATION_VERSION,
    }
}
