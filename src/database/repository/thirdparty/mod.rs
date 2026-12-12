use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use itertools::Itertools;
use log::debug;
use reqwest::Client;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryTrait, TransactionTrait};
use crate::database::errors::MalojaError;
use crate::database::repository::MalojaDB;
use crate::entity::{default_thirdparties, ThirdParty, ThirdPartyApiKind, ThirdPartyColumn};
use crate::third_party::{CanFetchArtistArtwork, LoadedThirdParty, ThirdPartyRateLimiter};

impl MalojaDB {

    /// Returns all configured servers, whether they can be used for anything or not, as a map from their ID.
    pub async fn get_thirdparty_servers(&self, client: &Client) -> Result<HashMap<u32, Box<dyn LoadedThirdParty>>, MalojaError> {
        let servers = ThirdParty::find()
            .all(&self.connection).await?;

        let valid: HashMap<u32, Box<dyn LoadedThirdParty>> = servers.into_iter().filter_map(|x| {
            let tp: Option<Box<dyn LoadedThirdParty>> = x.init_handler(client);
            let id = x.id;
            // for now ignore ones that didnt work
            tp.map(|x| (id, x))

        }).collect();

        Ok(valid)
    }
    
    // super ugly but ok: we can optionally pass the rate limiter in here to also update it with the loaded info
    pub async fn get_thirdparty_server(&self, id: u32, client: &Client, limiter: Option<&ThirdPartyRateLimiter>) -> Result<Option<Box<dyn LoadedThirdParty>>, MalojaError> {
        let server = ThirdParty::find_by_id(id)
            .one(&self.connection).await?;
        
        if let Some(limiter) = limiter
            && let Some(server) = &server
            && server.seconds_per_request != 0 { 
                limiter.set(server.id, Duration::from_secs(server.seconds_per_request as u64)).await;
        }
        
        let valid = server.and_then(|m| m.init_handler(client));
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
                Ok(a) => {}
            }
        }
        txn.commit().await?;
        Ok(())
    }
}