//! Minimal module to perform session checks and issue permits for the rest of the code.
//! Permits cannot be constructed from anywhere else. All protected actions should require them (but
//! need not consume them)
use crate::database::errors::MalojaError;
use crate::database::repository::MalojaDB;
use crate::database::repository::auth::types::MalojaToken;
use crate::entity::{Client, ClientColumn, ClientModel, ClientType};
use chrono::{Duration, TimeZone, Utc};
use sea_orm::QueryFilter;
use sea_orm::{ColumnTrait, IntoActiveModel};
use sea_orm::{Condition, EntityTrait, Iden, Set};

const WEB_SESSION_EXPIRY: Duration = Duration::days(30);
const EXPIRY_REFRESH_THRESHOLD: Duration = Duration::days(2);
const LAST_USED_REFRESH_THRESHOLD: Duration = Duration::seconds(30);

/// Can only be acquired by try_into() towards it from an Authorization
pub struct ScrobblePermit {
    _private: (),
    client: Option<ClientModel>,
}

// scrobbles with manually set origins; can be down converted into regular ScrobblePermit
pub struct AttributedScrobblePermit {
    _private: (),
}

/// Can only be acquired by try_into() towards it from an Authorization
pub struct AdminActionPermit {
    _private: (),
}

/// Can only be acquired by try_into() towards it from an Authorization
pub struct ImageUploadPermit {
    _private: (),
}

impl ScrobblePermit {
    pub fn get_client(&self) -> Option<ClientModel> {
        self.client.clone()
    }
}

impl From<&AttributedScrobblePermit> for ScrobblePermit {
    fn from(value: &AttributedScrobblePermit) -> Self {
        Self { _private: (), client: None }
    }
}

impl TryFrom<&Authorization> for ScrobblePermit {
    type Error = MalojaError;

    fn try_from(value: &Authorization) -> Result<Self, Self::Error> {
        match &value.source {
            AuthorizationSource::BrowserSession(client) => {
                Ok(Self { _private: (), client: Some(client.clone()) })
            }
            AuthorizationSource::APIKey(client) => {
                Ok(Self { _private: (), client: Some(client.clone()) })
            }
            AuthorizationSource::InternalImport => Ok(Self { _private: (), client: None }),
            AuthorizationSource::InternalNewLogin => Err(MalojaError::PermissionError {
                message:
                    "Internal: Login is a special Auth Source only used to create the new session."
                        .to_string(),
            }),
            AuthorizationSource::Test => Ok(Self { _private: (), client: None }),
        }
    }
}

impl TryFrom<&Authorization> for AttributedScrobblePermit {
    type Error = MalojaError;

    fn try_from(value: &Authorization) -> Result<Self, Self::Error> {
        match &value.source {
            AuthorizationSource::InternalImport => Ok(Self { _private: () }),
            _ => Err(MalojaError::PermissionError { message: "Internal: Scrobbling with arbitrary clients is only possible for the import process.".to_string() }),
        }
    }
}

impl TryFrom<&Authorization> for AdminActionPermit {
    type Error = MalojaError;

    fn try_from(value: &Authorization) -> Result<Self, Self::Error> {
        match value.source {
            AuthorizationSource::BrowserSession(_) => Ok(Self { _private: () }),
            AuthorizationSource::APIKey(_) => Err(MalojaError::PermissionError {
                message: "API Keys cannot perform admin actions".to_string(),
            }),
            AuthorizationSource::InternalImport => Ok(Self { _private: () }),
            AuthorizationSource::InternalNewLogin => Ok(Self { _private: () }),
            AuthorizationSource::Test => Ok(Self { _private: () }),
        }
    }
}

impl TryFrom<&Authorization> for ImageUploadPermit {
    type Error = MalojaError;

    fn try_from(value: &Authorization) -> Result<Self, Self::Error> {
        match value.source {
            AuthorizationSource::BrowserSession(_) => Ok(Self { _private: () }),
            AuthorizationSource::APIKey(_) => Err(MalojaError::PermissionError {
                message: "API Keys cannot upload images".to_string(),
            }),
            AuthorizationSource::InternalImport
            | AuthorizationSource::InternalNewLogin
            | AuthorizationSource::Test => Err(MalojaError::PermissionError {
                message: "Image upload is only possible from browser session".to_string(),
            }),
        }
    }
}

#[derive(Clone)]
pub struct Authorization {
    _private: (),
    source: AuthorizationSource,
}

#[derive(Clone)]
enum AuthorizationSource {
    BrowserSession(ClientModel),
    APIKey(ClientModel),
    InternalImport,
    InternalNewLogin,
    Test,
}

impl Authorization {
    fn try_from_client(client: ClientModel) -> Result<Self, MalojaError> {
        match client.client_type {
            ClientType::Session => Ok(Authorization {
                _private: (),
                source: AuthorizationSource::BrowserSession(client),
            }),
            ClientType::ApiKey => {
                Ok(Authorization { _private: (), source: AuthorizationSource::APIKey(client) })
            }
            ClientType::Imported => Err(MalojaError::PermissionError {
                message: "Imported keys cannot be used before being assigned a role.".to_string(),
            }),
        }
    }

    #[deprecated]
    pub fn tmp_for_import() -> Self {
        Self { _private: (), source: AuthorizationSource::InternalImport }
    }

    #[deprecated]
    pub fn tmp_for_login() -> Self {
        Self { _private: (), source: AuthorizationSource::InternalNewLogin }
    }

    #[cfg(test)]
    pub fn for_test() -> Self {
        Self { _private: (), source: AuthorizationSource::Test }
    }
}

// old system
// #[derive(Clone)]
// pub struct Permit {
//     _private: (),
//     grant: Grant,
// }
//
// #[derive(Clone)]
// enum Grant {
//     Session(ClientModel),
//     APIKey(ClientModel),
//     Import,
//     // tmp
//     NewLogin,
// }
//
// impl Permit {
//     fn try_from_client(client: ClientModel) -> Result<Self, MalojaError> {
//         let principal = match client.client_type {
//             ClientType::Session => Ok(Grant::Session(client)),
//             ClientType::ApiKey => Ok(Grant::APIKey(client)),
//             ClientType::Imported => Err(MalojaError::AuthError { message: "Imported keys cannot be used before being assigned a role.".to_string() }),
//         };
//         Ok(Self {
//             _private: (),
//             grant: principal?
//         })
//     }
//
//     // for now just check their usages, unlikely to accidentally call those in more places
//     pub fn from_import() -> Self {
//         Self {
//             _private: (),
//             grant: Grant::Import,
//         }
//     }
//     pub fn from_new_login() -> Self {
//         Self {
//             _private: (),
//             grant: Grant::NewLogin,
//         }
//     }
// }

impl MalojaDB {
    pub async fn authenticate_session(
        &self,
        session_token: MalojaToken,
    ) -> Result<Authorization, MalojaError> {
        let client = self.authenticate_client(session_token, ClientType::Session).await?;
        Authorization::try_from_client(client)
    }

    pub async fn authenticate_apikey(
        &self,
        api_key: MalojaToken,
    ) -> Result<Authorization, MalojaError> {
        let client = self.authenticate_client(api_key, ClientType::ApiKey).await?;
        Authorization::try_from_client(client)
    }

    /// Returns the Client corresponding to this Token, if there is one, and also updates its metadata if needed in regard
    /// to last use and expiry
    async fn authenticate_client(
        &self,
        token: MalojaToken,
        client_type: ClientType,
    ) -> Result<ClientModel, MalojaError> {
        let hash = token.hash();

        let c = Client::find()
            .filter(ClientColumn::ClientType.eq(client_type))
            .filter(
                Condition::any()
                    .add(ClientColumn::ValidUntil.gt(Utc::now().timestamp()))
                    .add(ClientColumn::ValidUntil.is_null()),
            )
            .filter(ClientColumn::Active.eq(true))
            .filter(ClientColumn::TokenHash.eq(hash))
            .one(&self.connection)
            .await?;

        if let Some(client) = c {
            let now = Utc::now();
            let last_used_needs_update = {
                let last_used_diff =
                    now - Utc.timestamp_opt(client.last_used_at.unwrap_or(0), 0).unwrap();
                last_used_diff > LAST_USED_REFRESH_THRESHOLD
            };
            let expiry_needs_update = {
                if client_type == ClientType::Session {
                    let expiry_diff =
                        Utc.timestamp_opt(client.valid_until.unwrap_or(0), 0).unwrap() - now;
                    expiry_diff < (WEB_SESSION_EXPIRY - EXPIRY_REFRESH_THRESHOLD)
                } else {
                    false
                }
            };
            if last_used_needs_update || expiry_needs_update {
                let mut client_active = client.into_active_model();
                client_active.last_used_at = Set(Some(now.timestamp()));
                if client_type == ClientType::Session {
                    client_active.valid_until = Set(Some((now + WEB_SESSION_EXPIRY).timestamp()));
                }
                let updated = Client::update(client_active).exec(&self.connection).await?;
                Ok(updated)
            } else {
                Ok(client)
            }
        } else {
            Err(MalojaError::AuthError { message: "Invalid authentication".to_string() })
        }
    }
}
