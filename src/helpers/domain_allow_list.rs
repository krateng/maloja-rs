use itertools::Itertools;
use sea_orm::{ColumnFromStrErr, DeriveValueType};
use serde::Serialize;
use std::collections::HashSet;
use std::fmt::{Display, Formatter};
use std::str::FromStr;
use url::{Host, Url};

/// Database-enabled simple domain allow list. No Protocol or Port, all subdomains are included.
#[derive(Clone, Debug, PartialEq, Eq, DeriveValueType, Serialize)]
#[sea_orm(value_type = "String", column_type = "Text")]
pub struct DomainAllowList(HashSet<Host>);

impl DomainAllowList {
    pub fn from_static_strings_drop_invalid(input: &[&str]) -> Self {
        let inner: HashSet<_> = input.iter().cloned().filter_map(to_valid_domain).collect();
        Self(inner)
    }

    pub fn add_domain(&mut self, input: String) -> bool {
        let domain = to_valid_domain(&input);
        if let Some(domain) = domain { self.0.insert(domain) } else { false }
    }

    pub fn check_domain(&self, host: Host) -> bool {
        if valid_domain(&host)
            && let Host::Domain(inner) = host
        {
            let parts: Vec<_> = inner.split('.').collect();
            for domain in &self.0 {
                if let Host::Domain(inner) = domain {
                    let compare_parts: Vec<_> = inner.split('.').collect();
                    if parts.ends_with(&compare_parts) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn check_url(&self, url: &Url) -> bool {
        let host = url.host();
        host.is_some_and(|h| self.check_domain(h.to_owned()))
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
        let hosts = s.split(';').filter_map(to_valid_domain).collect();
        Ok(DomainAllowList(hosts))
    }
}

fn valid_domain(input: &Host) -> bool {
    match input {
        Host::Domain(inner) => {
            inner.len() < 254
                && inner.split('.').all(|x| {
                    x.len() < 64
                        && !x.is_empty()
                        && !x.starts_with('-')
                        && !x.ends_with('-')
                        && x.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
        }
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
