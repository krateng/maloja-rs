pub mod filters;
mod images;
mod notifications;
mod pages;
mod pages_admin;
mod pages_admin_post;
mod web_auth;

use crate::api::mount_apis;
use crate::configuration::app_state::AppState;
use crate::entity::{Album, Artist, Track};
use crate::server::web_auth::{check_web_auth, require_web_auth};
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Router, middleware};
use axum_csp::{CspDirectiveType, CspHeaderBuilder, CspValue};
use pages::*;
use pages_admin::*;
use pages_admin_post::*;
use rust_embed::RustEmbed;
use tower_http::set_header::SetResponseHeaderLayer;

pub async fn run_server(state: &AppState) -> Result<(), std::io::Error> {
    // we pass state here only for the weird middleware, not yet to finish the app
    let app = create_app(state).await;
    let bind_address = format!("{}:{}", state.config.bind_address, state.config.port);
    let listener = tokio::net::TcpListener::bind(bind_address).await?;
    let stateful_app = app.with_state(state.clone());
    axum::serve(listener, stateful_app).await?;
    Ok(())
}

pub async fn create_app(state: &AppState) -> Router<AppState> {
    let mut app: Router<AppState> = Router::new();

    // TEMPLATES
    let public = Router::new()
        .route("/about", get(about))
        .route("/artist/{id}", get(info_artist))
        .route("/track/{id}", get(info_track))
        .route("/album/{id}", get(info_album))
        .route("/pulse", get(pulse))
        .route("/performance", get(performance))
        .route("/scrobbles", get(scrobbles))
        .route("/search", get(search))
        .route("/login", get(web_auth::login).post(web_auth::post_login));

    let secure = Router::new()
        .route("/admin_auth", get(admin_auth).post(post_admin_auth))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_web_auth));

    // IMAGES
    let images_get = Router::new()
        .route("/media/{id}", get(images::serve_media))
        .route("/media/artist/{id}", get(images::serve_media_for_entity::<Artist>))
        .route("/media/album/{id}", get(images::serve_media_for_entity::<Album>))
        .route("/media/track/{id}", get(images::serve_media_for_entity::<Track>));

    // IMAGE UPLOAD
    let images_post = Router::new()
        .route("/media/artist/{id}", post(images::upload_media::<Artist>))
        .route("/media/album/{id}", post(images::upload_media::<Album>))
        .route("/media/track/{id}", post(images::upload_media::<Track>))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_web_auth));

    let web = Router::new()
        .merge(secure)
        .merge(public)
        .merge(images_post)
        .merge(images_get)
        .route_layer(middleware::from_fn_with_state(state.clone(), check_web_auth));

    app = app.merge(web);

    // APIS
    app = mount_apis(app);

    // STATIC FILES AND SPECIAL
    app = app.fallback(static_handler);

    // SECURITY
    let csp_rules = CspHeaderBuilder::new()
        .add(CspDirectiveType::DefaultSrc, vec![CspValue::SelfSite])
        .add(CspDirectiveType::ScriptSource, vec![CspValue::SelfSite])
        // maybe move all styles out at some point?
        .add(CspDirectiveType::StyleSource, vec![CspValue::UnsafeInline, CspValue::SelfSite])
        .add(CspDirectiveType::StyleSourceAttr, vec![CspValue::UnsafeInline, CspValue::SelfSite])
        .add(CspDirectiveType::ImgSrc, vec![
            CspValue::SelfSite,
            //CspValue::Host { value: "https://img.shields.io".to_string() }
            //CspValue::Host { value: "https://coverartarchive.org".to_string() },
            //CspValue::Host { value: "https://archive.org".to_string() },
            //CspValue::Host { value: "https://*.archive.org".to_string() }
        ])
        .add(CspDirectiveType::ObjectSrc, vec![CspValue::None])
        .add(CspDirectiveType::BaseUri, vec![CspValue::None])
        .finish();

    app = app
        .layer(SetResponseHeaderLayer::if_not_present(header::CONTENT_SECURITY_POLICY, csp_rules))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ));

    app
}

#[derive(RustEmbed, Clone)]
#[folder = "web/static/"]
struct StaticFiles;

#[derive(RustEmbed, Clone)]
#[folder = "web/special/"]
struct SpecialFiles;

async fn static_handler(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    match StaticFiles::get(path) {
        Some(f) => {
            let mime = f.metadata.mimetype().to_owned();
            let mut response = f.data.into_response();
            let headers = response.headers_mut();
            headers
                .append(header::CONTENT_TYPE, HeaderValue::from_str(&mime).unwrap());
            headers
                .append(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=7200"));
            response
        }
        None => {
            // we could use simple .html append or smth but this is meant
            // for specific hardcoded paths that need to be explicitly spelled out
            let embedded = match path {
                "api_explorer" => SpecialFiles::get("api_explorer.html"),
                _ => None,
            };
            if let Some(f) = embedded {
                let mime = f.metadata.mimetype().to_owned();
                let mut response = f.data.into_response();
                let headers = response.headers_mut();
                headers
                    .append(header::CONTENT_TYPE, HeaderValue::from_str(&mime).unwrap());
                headers
                    .append(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=7200"));
                response
            } else {
                StatusCode::NOT_FOUND.into_response()
            }
        }
    }
}
