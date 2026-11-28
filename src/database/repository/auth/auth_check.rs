//! Minimal module to perform session checks and issue permits for the rest of the code.
//! Permits cannot be constructed from anywhere else. All protected actions should require them (but
//! need not consume them)
use chrono::{Duration, TimeZone, Utc};
use sea_orm::{Condition, EntityTrait, Set};
use sea_orm::{ColumnTrait, IntoActiveModel};
use sea_orm::QueryFilter;
use crate::database::errors::MalojaError;
use crate::database::repository::auth::hash_token;
use crate::database::repository::MalojaDB;
use crate::entity::{Client, ClientColumn, ClientModel, ClientType};


const WEB_SESSION_EXPIRY: Duration = Duration::days(30);
const EXPIRY_REFRESH_THRESHOLD: Duration = Duration::days(2);
const LAST_USED_REFRESH_THRESHOLD: Duration = Duration::seconds(30);


#[derive(Clone)]
pub struct Permit {
    _private: (),
    grant: Grant,
}

#[derive(Clone)]
enum Grant {
    Session(ClientModel),
    APIKey(ClientModel),
    Import,
    // tmp
    NewLogin,
}

impl Permit {
    fn try_from_client(client: ClientModel) -> Result<Self, MalojaError> {
        let principal = match client.client_type {
            ClientType::Session => Ok(Grant::Session(client)),
            ClientType::ApiKey => Ok(Grant::APIKey(client)),
            ClientType::Imported => Err(MalojaError::AuthError { message: "Imported keys cannot be used before being assigned a role.".to_string() }),
        };
        Ok(Self {
            _private: (),
            grant: principal?
        })
    }

    // TODO: these are public for now, refactor code to protect these as well for max security
    // for now just check their usages, unlikely to accidentally call those in more places
    pub fn from_import() -> Self {
        Self {
            _private: (),
            grant: Grant::Import,
        }
    }
    pub fn from_new_login() -> Self {
        Self {
            _private: (),
            grant: Grant::NewLogin,
        }
    }
}

impl MalojaDB {
    pub async fn authenticate_session(&self, session_token: String) -> Result<Permit, MalojaError> {
        let hash = hash_token(session_token);
        let now = Utc::now();
        let c = Client::find()
            .filter(ClientColumn::ClientType.eq(ClientType::Session))
            .filter(Condition::any()
                .add(ClientColumn::ValidUntil.gt(Utc::now().timestamp()))
                .add(ClientColumn::ValidUntil.is_null())
            )
            .filter(ClientColumn::Active.eq(true))
            .filter(ClientColumn::TokenHash.eq(hash))
            .one(&self.connection).await?;

        if let Some(client) = c {
            let last_used_diff = now - Utc.timestamp_opt(client.last_used_at.unwrap_or(0), 0).unwrap();
            let expiry_diff = Utc.timestamp_opt(client.valid_until.unwrap_or(0), 0).unwrap() - now;
            if last_used_diff > LAST_USED_REFRESH_THRESHOLD || expiry_diff < (WEB_SESSION_EXPIRY - EXPIRY_REFRESH_THRESHOLD) {
                let mut client_active = client.into_active_model();
                client_active.last_used_at = Set(Some(now.timestamp()));
                client_active.valid_until = Set(Some((now + WEB_SESSION_EXPIRY).timestamp()));
                let updated = Client::update(client_active).exec(&self.connection).await?;
                Permit::try_from_client(updated)
            }
            else {
                Permit::try_from_client(client)
            }
        }
        else {
            Err(MalojaError::AuthError { message: "Invalid authentication".to_string() })
        }
    }
}