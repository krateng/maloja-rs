use crate::database::errors::{MalojaError, info_from_path_rejection, info_from_query_rejection};
use crate::server::pages::SharedPage;
use askama::Template;
use axum::extract::FromRequestParts;
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{Html, IntoResponse, Response};
use serde::de::DeserializeOwned;

/// Error wrapper for the web server - should render as an HTML error page
pub(super) struct WebError(MalojaError);

/// Error wrapper for image endpoints and similar that need no HTML body on error
pub(super) struct FileServeError(MalojaError);

// generic implementation for everything that has into MalojaError
// it can now also go directly into WebError / FileServeError and skip the extra step
// this makes ? work
impl<E: Into<MalojaError>> From<E> for WebError {
    fn from(value: E) -> Self {
        WebError(value.into())
    }
}

impl<E: Into<MalojaError>> From<E> for FileServeError {
    fn from(value: E) -> Self {
        FileServeError(value.into())
    }
}

#[derive(Template)]
#[template(path = "error.html")]
struct WebErrorPage {
    code: StatusCode,
    name: &'static str,
    text: String,
    shared_page: SharedPage,
}

impl IntoResponse for WebError {
    fn into_response(self) -> Response {
        let info = self.0.info();
        let page = WebErrorPage {
            code: info.http_code,
            name: info.short_name,
            text: info.description,
            shared_page: SharedPage::default(),
        };
        (info.http_code, Html(page.render().unwrap()).into_response()).into_response()
    }
}

impl IntoResponse for FileServeError {
    fn into_response(self) -> Response {
        let info = self.0.info();
        // just raw text
        (info.http_code, info.description).into_response()
    }
}

pub fn not_found() -> Response {
    let p = WebErrorPage {
        code: StatusCode::NOT_FOUND,
        name: "PageNotFound",
        text: "This path does not exist in Maloja".to_string(),
        shared_page: SharedPage::default(),
    };
    Html(p.render().unwrap()).into_response()
}

// custom extractors to return real error pages even if it fails early

/// Wrapper around [`axum::extract::Path`] that turns rejections into Maloja Web Errors
pub(super) struct Path<T>(pub T);

impl<S, T> FromRequestParts<S> for Path<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = (StatusCode, Response);

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match axum::extract::Path::<T>::from_request_parts(parts, state).await {
            Ok(value) => Ok(Self(value.0)),

            Err(rejection) => {
                let info = info_from_path_rejection(rejection);
                let page = WebErrorPage {
                    code: info.http_code,
                    name: info.short_name,
                    text: info.description,
                    shared_page: SharedPage::default(),
                };
                Err((info.http_code, Html(page.render().unwrap()).into_response()))
            }
        }
    }
}

/// Wrapper around [`axum::extract::Query`] that turns rejections into Maloja Web Errors
pub(super) struct Query<T>(pub T);

impl<S, T> FromRequestParts<S> for Query<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = (StatusCode, Response);

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match axum::extract::Query::<T>::from_request_parts(parts, state).await {
            Ok(value) => Ok(Self(value.0)),
            Err(rejection) => {
                let info = info_from_query_rejection(rejection);
                let page = WebErrorPage {
                    code: info.http_code,
                    name: info.short_name,
                    text: info.description,
                    shared_page: SharedPage::default(),
                };
                Err((info.http_code, Html(page.render().unwrap()).into_response()))
            }
        }
    }
}
