use std::marker::PhantomData;
use reqwest::{Client, Url};
use sea_orm::{ActiveModelBehavior, DeriveEntityModel, NotSet, Set};
use sea_orm::entity::prelude::*;
use serde::Serialize;
use crate::database::errors::MalojaError;
use crate::entity::thirdparty::ThirdPartyApiKind;
use crate::third_party::audiodb::AudioDB;
use crate::third_party::musicbrainz::MusicBrainz;
use crate::third_party::LoadedThirdParty;

#[derive(Eq, PartialEq, Hash, Debug, Clone, DeriveEntityModel, Serialize)]
#[sea_orm(table_name = "thirdparty_servers")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: u32,

    pub api_kind: ThirdPartyApiKind,
    #[sea_orm(default_value = 0)]
    pub seconds_per_request: u32,

    pub url: String,
    pub api_key: Option<String>,

    #[sea_orm(default_value = false)]
    pub active_metadata: bool,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl Model {

    // all checks will be done when downcasting
    // none here means this is not a valid handler
    // this should be done per request, so the state only keeps the client
    pub fn init_handler(&self, client: &Client) -> Option<Box<dyn LoadedThirdParty>> {
        match self.api_kind {
            ThirdPartyApiKind::MusicBrainzWS => {
                let lb = MusicBrainz::new(self.url.parse().unwrap(), client);
                Some(Box::new(lb))
            },
            ThirdPartyApiKind::AudioDB => {
                let adb = AudioDB::new(self.url.parse().unwrap(), client, self.api_key.clone()?);
                Some(Box::new(adb))
            },
            ThirdPartyApiKind::Local => None,
            _ => todo!()
        }
    }
}


pub fn default_thirdparties() -> Vec<ActiveModel> {
    // make these count down from 99 so we have enough space to add, and user created always use
    // higher ids
    let predefined = vec![
        ActiveModel {
            id: Set(99),
            api_kind: Set(ThirdPartyApiKind::MusicBrainzWS),
            seconds_per_request: Set(2),
            url: Set("https://musicbrainz.org/ws/2/".to_string()),
            api_key: NotSet,
            active_metadata: NotSet,
        },
        ActiveModel {
            id: Set(98),
            api_kind: Set(ThirdPartyApiKind::AudioDB),
            seconds_per_request: Set(2),
            url: Set("https://www.theaudiodb.com/api/v1/".to_string()),
            api_key: Set(Some("123".to_string())),
            active_metadata: NotSet,
        },
        // NEVER REMOVE THIS
        // fake source so we can have much more elegant checks on the artwork table
        ActiveModel {
            id: Set(1),
            api_kind: Set(ThirdPartyApiKind::Local),
            seconds_per_request: Set(0),
            url: Set("".to_string()),
            api_key: Set(None),
            active_metadata: Set(true),
        }
    ];

    predefined
}