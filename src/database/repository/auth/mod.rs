pub mod auth_check;
pub mod types;

use crate::database::errors::MalojaError;
use crate::database::repository::MalojaDB;
use crate::database::repository::auth::types::MalojaToken;
use crate::entity::{
    Client, ClientActiveModel, ClientColumn, ClientModel, ClientType, Login, LoginActiveModel,
    Scrobble, ScrobbleColumn, Singleton, StoredPasswordHash,
};
use auth_check::{AdminActionPermit, Authorization};
use base64::Engine;
use base64::engine::general_purpose;
use chrono::Utc;
use csscolorparser::NAMED_COLORS;
use rand::seq::IndexedRandom;
use sea_orm::sea_query::{Condition, Query};
use sea_orm::{ColumnTrait, EntityTrait, IntoActiveModel};
use sea_orm::{NotSet, QueryFilter, Set};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

impl MalojaDB {
    pub async fn get_clients(&self) -> Result<SortedClientList, MalojaError> {
        let mut result = Client::find().all(&self.connection).await?;
        result.sort_by(|x, y| {
            x.active.cmp(&y.active).then_with(|| x.last_used_at.cmp(&y.last_used_at))
        });
        result.reverse();
        let (mut sessions, mut api_keys, mut imported) = (vec![], vec![], vec![]);
        result.into_iter().for_each(|x| match x.client_type {
            ClientType::Session => sessions.push(x),
            ClientType::ApiKey => api_keys.push(x),
            ClientType::Imported => imported.push(x),
        });
        Ok(SortedClientList { api_keys, sessions, imported })
    }

    // new clients

    async fn create_client(
        &self,
        identifier: String,
        active: bool,
        created_at: Option<i64>,
        client_type: ClientType,
        custom_display: String,
        _permit: &AdminActionPermit,
    ) -> Result<(ClientModel, MalojaToken), MalojaError> {
        let token = MalojaToken::generate_new();

        let display = match client_type {
            ClientType::Session => custom_display,
            ClientType::ApiKey => token.censored(),
            ClientType::Imported => "".to_owned(),
        };
        let insert = ClientActiveModel {
            id: NotSet,
            identifier: Set(identifier),
            active: Set(active),
            created_at: Set(created_at),
            last_used_at: Set(None),
            valid_until: Set(None),
            token_hash: Set(token.hash()),
            display: Set(display),
            client_type: Set(client_type),
        };
        let result = Client::insert(insert).exec_with_returning(&self.connection).await?;
        Ok((result, token))
    }

    pub async fn import_client(&self, identifier: String) -> Result<u32, MalojaError> {
        let existing = Client::find()
            .filter(ClientColumn::Identifier.eq(&identifier))
            .one(&self.connection)
            .await?;
        if let Some(client) = existing {
            Ok(client.id)
        } else {
            let (client, _) = self
                .create_client(
                    identifier,
                    false,
                    Some(Utc::now().timestamp()),
                    ClientType::Imported,
                    "".to_owned(),
                    &(&Authorization::tmp_for_import()).try_into()?,
                )
                .await?;
            Ok(client.id)
        }
    }

    pub async fn create_api_key(
        &self,
        identifier: String,
        permit: &AdminActionPermit,
    ) -> Result<MalojaToken, MalojaError> {
        let (_, token) = self
            .create_client(
                identifier,
                true,
                Some(Utc::now().timestamp()),
                ClientType::ApiKey,
                "".to_owned(),
                permit,
            )
            .await?;
        Ok(token)
    }

    // login

    pub async fn login(
        &self,
        session_id: Option<u32>,
        password: String,
        user_agent: Option<String>,
    ) -> Result<Option<MalojaToken>, MalojaError> {
        let pw_correct = self.check_password(password).await?;

        let perm = (&Authorization::tmp_for_login()).try_into()?;

        if pw_correct {
            if let Some(session_id) = session_id {
                let token = self.rotate_key(session_id, Some(true), &perm).await?;
                Ok(Some(token))
            } else {
                let now = Utc::now().timestamp();
                let identifier: String =
                    user_agent.clone().unwrap_or("UNKNOWN".to_string()).chars().take(7).collect();
                let identifier = format!("{}_{}", identifier, now);
                let (_, token) = self
                    .create_client(
                        identifier,
                        true,
                        Some(Utc::now().timestamp()),
                        ClientType::Session,
                        user_agent.unwrap_or("".to_owned()),
                        &perm,
                    )
                    .await?;
                Ok(Some(token))
            }
        } else {
            Ok(None)
        }
    }

    // pw

    pub async fn check_password(&self, password: String) -> Result<bool, MalojaError> {
        let login = Login::find_by_id(Singleton::Only).one(&self.connection).await?;
        let login = login.ok_or(MalojaError::EntityNotFound { id: 1 })?;
        Ok(login.password_hash.check_pw(&password))
    }

    pub async fn set_password(
        &self,
        password: String,
        _permit: &AdminActionPermit,
    ) -> Result<(), MalojaError> {
        let login = Login::find_by_id(Singleton::Only).one(&self.connection).await?;
        let login = login.ok_or(MalojaError::EntityNotFound { id: 1 })?;
        let hash = StoredPasswordHash::from_pw(&password)?;
        let mut active = login.into_active_model();
        active.password_hash = Set(hash);
        active.app_generated = Set(false);
        Login::update(active).exec_without_returning(&self.connection).await?;
        Ok(())
    }

    pub async fn set_initial_password(&self) -> Result<PasswordState, MalojaError> {
        let login = Login::find_by_id(Singleton::Only).one(&self.connection).await?;
        match login {
            // already have a pw set
            Some(login) => match login.app_generated {
                true => Ok(PasswordState::AppGeneratedStillSet),
                false => Ok(PasswordState::AllGood),
            },
            // no pw, generate new
            None => {
                let pw = generate_password();
                let login = LoginActiveModel {
                    password_hash: Set(StoredPasswordHash::from_pw(&pw)?),
                    id: Set(Singleton::Only),
                    app_generated: Set(true),
                };
                Login::insert(login).exec_without_returning(&self.connection).await?;
                Ok(PasswordState::NewlyGenerated(pw))
            }
        }
    }

    // admin

    pub async fn change_client_type(
        &self,
        client_id: u32,
        target_type: ClientType,
        _permit: &AdminActionPermit,
    ) -> Result<ClientModel, MalojaError> {
        let client = Client::find_by_id(client_id).one(&self.connection).await?;
        if let Some(client) = client {
            let mut active = client.into_active_model();
            active.client_type = Set(target_type);
            let res = Client::update(active).exec(&self.connection).await?;
            Ok(res)
        } else {
            Err(MalojaError::EntityNotFound { id: client_id })
        }
    }

    pub async fn rotate_key(
        &self,
        client_id: u32,
        set_active: Option<bool>,
        _permit: &AdminActionPermit,
    ) -> Result<MalojaToken, MalojaError> {
        let client = Client::find_by_id(client_id).one(&self.connection).await?;
        if let Some(client) = client {
            let token = MalojaToken::generate_new();
            let is_api_key = client.client_type == ClientType::ApiKey;
            let mut active_model = client.into_active_model();
            active_model.token_hash = Set(token.hash());
            if is_api_key {
                active_model.display = Set(token.censored());
            }
            if let Some(set_active) = set_active {
                active_model.active = Set(set_active);
                if !set_active {
                    active_model.valid_until = Set(None);
                }
            }
            Client::update(active_model).exec_without_returning(&self.connection).await?;
            Ok(token)
        } else {
            Err(MalojaError::EntityNotFound { id: client_id })
        }
    }

    pub async fn clear_unused(
        &self,
        client_type: ClientType,
        _permit: &AdminActionPermit,
    ) -> Result<(), MalojaError> {
        let used_clients = Query::select()
            .column(ScrobbleColumn::OriginClientId)
            .from(Scrobble)
            .and_where(ScrobbleColumn::OriginClientId.is_not_null())
            .to_owned();

        Client::delete_many()
            .filter(ClientColumn::Id.not_in_subquery(used_clients))
            .filter(ClientColumn::ClientType.eq(client_type))
            .filter(ClientColumn::Active.eq(false))
            .exec(&self.connection)
            .await?;

        Ok(())
    }
}

/// Sorts all client types first by active, then by last used
pub struct SortedClientList {
    pub api_keys: Vec<ClientModel>,
    pub sessions: Vec<ClientModel>,
    pub imported: Vec<ClientModel>,
}

pub enum PasswordState {
    AllGood,
    AppGeneratedStillSet,
    NewlyGenerated(String),
}

#[rustfmt::skip]
fn generate_password() -> String {
    static COLORS: LazyLock<Vec<&'static str>> =
        LazyLock::new(|| NAMED_COLORS.keys().map(|k| k.as_str()).collect());

    const ADJECTIVES: &[&str] = &[
        "sleepy", "angry", "excited", "happy", "cute", "frivolous", "playful", "scheming", "giddy",
        "confident", "assertive", "gleeful", "energetic", "motivated", "tired", "content",
        "relaxed",
    ];
    const IDOLS: &[&str] = &[
        "soyeon", "yuqi", "miyeon", "shuhua", "minnie", "jennie", "lisa", "rose", "jisoo", "jihyo",
        "tzuyu", "mina", "dahyun", "momo", "nancy", "yeonhee", "jisun", "chaewon", "wendy",
        "seolhyun", "sorn", "hyuna", "jeonghwa", "elly", "hani", "solar", "hwasa", "akali", "yura",
    ];
    const ACTIONS: &[&str] = &[
        "sings", "hums", "dances", "vibes", "aurafarms", "sits", "stares", "smirks", "poses",
        "yells", "whispers", "raps", "beatboxes", "battles", "whistles", "cycles", "lounges",
        "waits", "ponders",
    ];
    const PREPOSITIONS1: &[&str] = &[
        "on", "in", "beside", "over", "under", "inside", "within", "above", "underneath", "behind",
    ];
    const ARTICLES: &[&str] = &[
        "the", "a", "my", "our", "her", "your", "some", "every", "any", "this", "that",
    ];
    const ADJECTIVES2: &[&str] = &[
        "cozy", "beautiful", "gorgeous", "cold", "comfy", "cute", "historic", "tiny",
        "breathtaking", "wondrous", "magical", "modern", "grand", "huge", "charming", "shiny",
    ];
    const LANDSCAPES: &[&str] = &[
        "forest", "glacier", "mountain", "tundra", "boreal", "arctic", "urban",
    ];
    const TRAINS: &[&str] = &[
        "train", "tram", "metro", "lrt", "sbahn", "hsr", "maglev", "tunnelbana", "rail",
    ];
    const PLACES: &[&str] = &[
        "station", "depot", "stop", "platform", "terminus", "junction", "siding", "yard",
        "tunnel", "viaduct", "interchange",
    ];
    const PREPOSITIONS2: &[&str] = &[
        "in", "by", "at", "near", "outside", "past",
    ];
    const DIRECTIONS: &[&str] = &[
        "central", "western", "eastern", "northern", "southern", "outer", "inner",
    ];
    const CITIES: &[&str] = &[
        "vienna", "berne", "chur", "lucerne", "stuttgart", "krakow", "warsaw", "budapest",
        "belgrade", "moscow", "stpetersburg", "stockholm", "helsinki", "tallinn", "riga", "oslo",
        "kyiv", "prague", "antwerp", "amsterdam", "brussels", "ulm", "munich", "augsburg",
        "istanbul", "antioch", "jerusalem", "axum", "alexandria", "ctesiphon", "baghdad", "tehran",
        "merv", "bukhara", "samarkand", "tashkent", "kokand", "kashgar", "yarkand", "khotan",
        "dunhuang", "changan", "nanjing",
    ];

    let slots = [
        ADJECTIVES,
        IDOLS,
        ACTIONS,
        PREPOSITIONS1,
        ARTICLES,
        ADJECTIVES2,
        COLORS.as_slice(),
        LANDSCAPES,
        TRAINS,
        PLACES,
        PREPOSITIONS2,
        DIRECTIONS,
        CITIES,
    ];

    let mut rng = rand::rng();
    let words: Vec<_> =
        slots.into_iter().map(|slot| *slot.choose(&mut rng).expect("Static list")).collect();
    words.join("-")
}
