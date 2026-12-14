use askama::Template;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use sea_orm::Iden;
use crate::database::errors::MalojaError;
use crate::server::pages::SharedPage;

pub(super) struct WebError(MalojaError);

// generic implementation for everything that has into MalojaError
// it can now also go directly into WebError and skip the extra step
// this makes ? work
impl<E: Into<MalojaError>> From<E> for WebError {
    fn from(value: E) -> Self {
        WebError(value.into())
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
        Html(page.render().unwrap()).into_response()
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