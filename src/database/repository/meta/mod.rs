use sea_orm::{EntityTrait, IntoActiveModel, Set};
use crate::database::errors::MalojaError;
use crate::database::repository::MalojaDB;
use crate::entity::{MetaKey, Version, VersionActiveModel};

impl MalojaDB {

    /// Returns the database value of this meta key, also setting it to the current app value if
    /// it's missing
    pub async fn get_meta_key(&self, key: MetaKey) -> Result<u32, MalojaError> {
        let version = Version::find_by_id(key).one(&self.connection).await?;
        if let Some(version) = version {
            Ok(version.value)
        }
        else {
            self.set_meta_key(key).await
        }
    }

    /// Sets the database value of this meta key to the app's current value
    pub async fn set_meta_key(&self, key: MetaKey) -> Result<u32, MalojaError> {
        let value = get_current(&key);
        let version = Version::find_by_id(key).one(&self.connection).await?;
        match version {
            Some(version) => {
                let mut am = version.into_active_model();
                am.value = Set(value);
                Version::update(am).exec(&self.connection).await?;
            },
            None => {
                let am = VersionActiveModel { key: Set(key), value: Set(value) };
                Version::insert(am).exec(&self.connection).await?;
            },
        };
        Ok(value)
    }
}

fn get_current(key: &MetaKey) -> u32 {
    match key {
        MetaKey::NormalizationVersion => 1
    }
}