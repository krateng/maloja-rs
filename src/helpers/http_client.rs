use crate::database::errors::MalojaError;
use crate::helpers::domain_allow_list::DomainAllowList;
use crate::third_party::USER_AGENT;
use reqwest::{Client, RequestBuilder};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, RwLock};
use tokio::time::{Instant, sleep_until};
use url::Url;

/// Wrapper HTTP client that restricts itself to a given domain
/// allow list, and optionally blocks local requests
#[derive(Clone)]
pub struct ExternalClient {
    allowed_domains: DomainAllowList,
    allow_local: bool,
    client: Client,
}

impl ExternalClient {
    fn new(allowed_domains: DomainAllowList, allow_local: bool) -> Self {
        Self {
            allowed_domains,
            allow_local,
            client: Client::builder().user_agent(USER_AGENT).build().unwrap(),
        }
    }
}

/// Gate that allows access to the underlying [`ExternalClient`] at the specified rate limit.
/// Each user can then use the client without further rate limiting.
#[derive(Clone)]
pub struct ExternalClientGate {
    client: ExternalClient,
    rate_limiter: RateLimiter,
}

/// Global state registry that allows everyone to register a permanent stateful client identified by
/// ID, and everyone to use any client by ID.
// outer rwlock: we need to dynamically insert new entries and potentially update rate limit
// inner arc: so we can take it out of the lock quickly and use it without blocking others
pub struct ExternalClientRegistry(RwLock<HashMap<u32, Arc<ExternalClientGate>>>);

impl ExternalClientRegistry {
    pub fn new() -> Self {
        Self(RwLock::new(HashMap::new()))
    }
    pub async fn set(
        &self,
        id: u32,
        allowed_domains: DomainAllowList,
        allow_local: bool,
        rate_limiter: RateLimiter,
    ) {
        let client = ExternalClient::new(allowed_domains, allow_local);
        let gate = ExternalClientGate { client, rate_limiter };
        self.0.write().await.insert(id, Arc::new(gate));
    }

    pub async fn get(&self, id: u32) -> Option<ExternalClient> {
        let read_guard = self.0.read().await;
        let gate = read_guard.get(&id).cloned();
        drop(read_guard);
        if let Some(gate) = gate {
            gate.rate_limiter.wait().await;
            Some(gate.client.clone())
        } else {
            None
        }
    }

    pub async fn set_or_update(
        &self,
        id: u32,
        allowed_domains: DomainAllowList,
        allow_local: bool,
        wait_duration: Option<Duration>,
    ) {
        let gate = self.0.read().await.get(&id).cloned();
        if let Some(gate) = gate {
            if gate.rate_limiter.wait == wait_duration
                || gate.client.allow_local == allow_local
                || gate.client.allowed_domains == allowed_domains
            {
                // no need to update
                return;
            }
        }
        // if none there or we need to update
        let gate = Arc::new(ExternalClientGate {
            client: ExternalClient::new(allowed_domains, allow_local),
            rate_limiter: RateLimiter::new(wait_duration),
        });

        self.0.write().await.insert(id, gate.clone());
    }
}

impl ExternalClient {
    pub fn get(&self, url: Url) -> Result<RequestBuilder, MalojaError> {
        if !self.allowed_domains.check_url(&url) {
            Err(MalojaError::ThirdPartyDomainPermissionError { url })
        } else {
            let request_builder = self.client.get(url);
            Ok(request_builder)
        }
    }
}

#[derive(Clone)]
struct RateLimiter {
    wait: Option<Duration>,
    next_slot: Arc<Mutex<Instant>>,
}

impl RateLimiter {
    pub fn new(wait: Option<Duration>) -> Self {
        Self { wait, next_slot: Arc::new(Mutex::new(Instant::now())) }
    }

    pub fn set_wait(&mut self, wait: Option<Duration>) {
        self.wait = wait;
    }

    pub async fn wait(&self) {
        match self.wait {
            Some(duration) => {
                let mut next = self.next_slot.lock().await;
                let my_slot = next.max(Instant::now());
                *next = my_slot + duration;
                drop(next);
                sleep_until(my_slot).await;
            }
            None => {}
        }
    }
}
