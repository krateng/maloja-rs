use crate::database::errors::MalojaError;
use crate::database::repository::MalojaDB;
use crate::entity::{ThirdParty, default_thirdparties};
use crate::third_party::{LoadedThirdParty};
use itertools::Itertools;
use reqwest::Client;
use sea_orm::{EntityTrait, TransactionTrait};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use crate::helpers::ExternalClientRegistry;

impl MalojaDB {
    /// Returns all configured servers, whether they can be used for anything or not, as a map from their ID.
    pub async fn get_thirdparty_servers(
        &self,
    ) -> Result<HashMap<u32, Box<dyn LoadedThirdParty>>, MalojaError> {
        let servers = ThirdParty::find().all(&self.connection).await?;

        let valid: HashMap<u32, Box<dyn LoadedThirdParty>> = servers
            .into_iter()
            .filter_map(|x| {
                let tp: Option<Box<dyn LoadedThirdParty>> = x.init_handler();
                let id = x.id;
                // for now ignore ones that didnt work
                tp.map(|x| (id, x))
            })
            .collect();

        Ok(valid)
    }

    // super ugly but ok: we can optionally pass the client registry in to update it with
    // loaded info
    pub async fn get_thirdparty_server(
        &self,
        id: u32,
        registry: Option<Arc<ExternalClientRegistry>>
    ) -> Result<Option<Box<dyn LoadedThirdParty>>, MalojaError> {
        let server = ThirdParty::find_by_id(id).one(&self.connection).await?;

        if let Some(registry) = registry
            && let Some(server) = &server
        {
            let dur = Duration::from_secs(server.seconds_per_request as u64);
            let dur = if dur.is_zero() { None } else { Some(dur) };
            registry.set_or_update(server.id, server.valid_domains.clone(), false, dur).await;
        }

        let valid = server.and_then(|m| m.init_handler());
        Ok(valid)
    }

    pub async fn write_default_servers(&self) -> Result<(), MalojaError> {
        let servers = default_thirdparties();
        let txn = self.connection.begin().await?;
        for server in servers {
            match ThirdParty::insert(server.clone()).exec(&txn).await {
                Err(_) => {
                    ThirdParty::update(server).exec(&txn).await?;
                }
                Ok(_a) => {}
            }
        }
        txn.commit().await?;
        Ok(())
    }
}
