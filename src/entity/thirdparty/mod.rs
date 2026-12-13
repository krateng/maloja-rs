use std::collections::HashSet;
use std::fmt::{Display, Formatter};
use std::str::FromStr;
use itertools::Itertools;
use sea_orm::{ColIdx, ColumnFromStrErr, ColumnType, DeriveActiveEnum, DeriveValueType, EnumIter, QueryResult, TryGetError, TryGetable, Value};
use sea_orm::sea_query::{ArrayType, Nullable, ValueType, ValueTypeErr};
use serde::{Deserialize, Serialize};
use url::{Host, ParseError};

pub mod server;


#[derive(Eq, PartialEq, Hash, Debug, Clone, DeriveActiveEnum, EnumIter, Serialize)]
#[sea_orm(rs_type = "String", db_type = "Text", rename_all = "snake_case")]
pub enum ThirdPartyApiKind {
    Local,
    AudioScrobbler,
    Spotify,
    AudioDB,
    Deezer,
    MusicBrainzWS,
    Subsonic,
}

#[derive(Clone, Debug, PartialEq, Eq, DeriveValueType)]
#[sea_orm(value_type = "String", column_type = "Text")]
pub struct DomainAllowList(HashSet<Host>);

impl DomainAllowList {
    pub fn from_static_strings_drop_invalid(input: &[&str]) -> Self {
        let inner: HashSet<_> = input
            .iter()
            .cloned()
            .filter_map(to_valid_domain)
            .collect();
        Self(inner)
    }

    pub fn add_domain(&mut self, input: String) -> bool {
        let domain = to_valid_domain(&input);
        if let Some(domain) = domain {
            self.0.insert(domain)
        }
        else {
            false
        }
    }
}

impl Display for DomainAllowList {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.iter().map(|x| x.to_string()).join(";"))
    }
}

impl FromStr for DomainAllowList {
    type Err = ColumnFromStrErr;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let hosts = s
            .split(';')
            .filter_map(to_valid_domain)
            .collect();
        Ok(DomainAllowList(hosts))
    }
}

fn valid_domain(input: &Host) -> bool {
    match input {
        Host::Domain(inner) => {
            inner.len() < 254
                && inner.split('.')
                .all(|x|
                    x.len() < 64
                        && !x.is_empty()
                        && !x.starts_with('-')
                        && !x.ends_with('-')
                        && x.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                )

        },
        _ => false,
    }
}
fn to_valid_domain(input: &str) -> Option<Host> {
    let host = Host::parse(input).ok()?;
    match valid_domain(&host) {
        true => Some(host),
        false => None,
    }
}

