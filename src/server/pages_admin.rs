use std::sync::Arc;
use super::filters;
use crate::AppState;
use crate::configuration::config::MalojaConfig;
use crate::entity::ClientModel;
use crate::server::notifications::{Notification, Toast};
use crate::server::pages::SharedPage;
use askama::Template;
use axum::Form;
use axum::extract::{Path, Query, State};
use axum::http::HeaderValue;
use axum::response::{Html, IntoResponse, Response};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use time::Duration;

struct SharedAdmin {
    current_page: &'static str,
}

#[derive(Template)]
#[template(path = "admin_auth.html")]
pub struct AdminAuthPage {
    config: Arc<MalojaConfig>,
    sessions: Vec<ClientModel>,
    api_keys: Vec<ClientModel>,
    imported: Vec<ClientModel>,
    shared_page: SharedPage,
    shared_admin: SharedAdmin,
}

pub async fn admin_auth(jar: CookieJar, State(state): State<AppState>) -> Response {
    let clients = state.db.get_clients().await.unwrap();
    let p = AdminAuthPage {
        config: state.config,
        sessions: clients.sessions,
        api_keys: clients.api_keys,
        imported: clients.imported,
        shared_page: SharedPage { notifications: extract_flash_cookies_full(jar), logged_in: true },
        shared_admin: SharedAdmin { current_page: "auth" }
    };
    Html(p.render().unwrap()).into_response()
}

fn extract_flash_cookie(jar: CookieJar) -> Option<Toast> {
    let cookie = jar.get("flash_message");
    if let Some(cookie) = cookie
        && let Some(notif) = Notification::from_cookie(cookie.value())
    {
        Some(notif.into_toast())
    } else {
        None
    }
}
pub fn extract_flash_cookies_full(jar: CookieJar) -> Vec<Toast> {
    let toast = extract_flash_cookie(jar);
    if let Some(toast) = toast { vec![toast] } else { Vec::new() }
}
