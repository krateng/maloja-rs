use std::sync::Arc;
use crate::AppState;
use crate::configuration::config::MalojaConfig;
use crate::database::repository::auth::auth_check::Authorization;
use crate::database::repository::auth::types::MalojaToken;
use crate::entity::ClientModel;
use crate::server::notifications::Notification;
use crate::server::pages::SharedPage;
use crate::server::pages_admin::extract_flash_cookies_full;
use crate::server::pages_admin_post::redirect_with_flash_cookie;
use askama::Template;
use axum::extract::{OriginalUri, Query, Request, State};
use axum::http::header::WWW_AUTHENTICATE;
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::{Extension, Form};
use axum_extra::TypedHeader;
use axum_extra::extract::CookieJar;
use axum_extra::extract::cookie::{Cookie, SameSite};
use axum_extra::headers::UserAgent;
use serde::Deserialize;
use time::SignedDuration;

const SESSION_COOKIE: &str = "session";

#[derive(Template)]
#[template(path = "login.html")]
pub struct LoginPage {
    config: Arc<MalojaConfig>,
    sessions: Vec<ClientModel>,
    shared_page: SharedPage,
}

#[derive(Deserialize)]
pub struct QueryLogin {
    pub target: Option<String>,
}

pub async fn login(
    State(state): State<AppState>,
    Query(params_login): Query<QueryLogin>,
    jar: CookieJar,
) -> Response {
    if check_auth(jar.clone(), state.clone()).await.is_some() {
        // already logged in
        Redirect::to(&params_login.target.unwrap_or("/".to_owned())).into_response()
    } else {
        let clients = state.db.get_clients().await.unwrap();
        let p = LoginPage {
            config: state.config,
            sessions: clients.sessions,
            shared_page: SharedPage {
                notifications: extract_flash_cookies_full(jar),
                logged_in: false,
            },
        };
        Html(p.render().unwrap()).into_response()
    }
}

#[derive(Deserialize)]
pub struct FormLogin {
    password: String,
    session_id: u32,
}

pub async fn post_login(
    State(state): State<AppState>,
    Query(params_login): Query<QueryLogin>,
    user_agent: Option<TypedHeader<UserAgent>>,
    OriginalUri(uri): OriginalUri,
    Form(form_login): Form<FormLogin>,
) -> Response {
    let session_id = match form_login.session_id {
        0 => None,
        id => Some(id),
    };
    let user_agent = user_agent.map(|x| x.to_string());
    let result = state.db.login(session_id, form_login.password, user_agent).await.unwrap();
    if let Some(session_token) = result {
        let target = match params_login.target {
            Some(target) if is_safe_target(&target) => target,
            _ => "/".into(),
        };
        let r = Redirect::to(&target);
        let jar = CookieJar::new();
        let cookie = Cookie::build((SESSION_COOKIE, session_token.show()))
            .http_only(true)
            .secure(true) // need to drop if anyone uses this without ssl rev proxy
            .same_site(SameSite::Strict)
            .path("/")
            // client side doesnt need to invalidate session token
            .max_age(SignedDuration::weeks(50000));

        (jar.add(cookie), r).into_response()
    } else {
        //let uri = uri.path_and_query().map(|x| x.as_str()).unwrap_or("/login");
        // we cant redirect to a full query path because we use the same string
        // to set the flash cookie. separate this? or maybe to a full typed handling
        redirect_with_flash_cookie("/login", Notification::WrongPassword)
    }
}

fn is_safe_target(target: &str) -> bool {
    let b = target.as_bytes();
    b.first() == Some(&b'/') && b.get(1).is_none_or(u8::is_ascii_lowercase)
}

#[derive(Clone)]
pub enum Viewer {
    Anonymous,
    LoggedIn(Authorization),
}

pub async fn check_web_auth(
    State(state): State<AppState>,
    jar: CookieJar,
    mut request: Request,
    next: Next,
) -> Response {
    if let Some(auth) = check_auth(jar, state).await {
        // call route handler if logged in
        request.extensions_mut().insert(Viewer::LoggedIn(auth));
    } else {
        request.extensions_mut().insert(Viewer::Anonymous);
    }
    next.run(request).await
}

pub async fn require_web_auth(
    State(state): State<AppState>,
    Extension(viewer): Extension<Viewer>,
    mut request: Request,
    next: Next,
) -> Response {
    match viewer {
        Viewer::LoggedIn(auth) => {
            request.extensions_mut().insert(auth);
            next.run(request).await
        }
        Viewer::Anonymous => {
            // if not, generate target query
            let uri = request
                .extensions()
                .get::<OriginalUri>()
                .map(|OriginalUri(u)| u)
                .unwrap_or_else(|| request.uri());
            let target = uri.path_and_query().map(|pq| pq.as_str()).unwrap_or("/");
            let query = form_urlencoded::Serializer::new(String::new())
                .append_pair("target", target)
                .finish();

            // redirect
            Redirect::to(&format!("/login?{}", query)).into_response()
        }
    }
}

async fn check_auth(jar: CookieJar, state: AppState) -> Option<Authorization> {
    let session_cookie = jar.get(SESSION_COOKIE);
    if let Some(session_cookie) = session_cookie {
        let session_token = MalojaToken::from_str(session_cookie.value()).ok()?;
        state.db.authenticate_session(session_token).await.ok()
    } else {
        None
    }
}
