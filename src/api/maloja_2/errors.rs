//! Logic to turn errors that might bubble up from anywhere in the Application into proper HTTP
//! responses using our body schema and the appropriate status codes.
//! We also intercept Axum's extractors to turn them into the same response schema.
use axum::extract::FromRequestParts;
use axum::extract::path::ErrorKind;
use axum::extract::rejection::{FailedToDeserializeQueryString, PathRejection, QueryRejection};
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::Json;
use axum::response::{IntoResponse, Response};
use serde::de::DeserializeOwned;
use serde::Serialize;
use utoipa::ToSchema;
use crate::database::errors::MalojaError;

#[derive(Serialize, ToSchema)]
#[schema(title = "Error")]
pub(super) struct APIErrorBody {
    #[schema(example = "BadSong")]
    error_type: &'static str,
    #[schema(example = "The submitted song is not a bop. Try listening to some (G)I-DLE instead!")]
    description: String,
}

pub struct APIError(MalojaError);

// generic implementation for everything that has into MalojaError
// it can now also go directly into APIError and skip the extra step
// this makes ? work
// it also covers MalojaError itself because everything impls Into itself
impl<E: Into<MalojaError>> From<E> for APIError {
    fn from(value: E) -> Self {
        APIError(value.into())
    }
}

impl IntoResponse for APIError {
    fn into_response(self) -> Response {
        let info = self.0.info();
        (
            info.http_code,
            Json(APIErrorBody {
                error_type: info.short_name,
                description: info.description,
            })
        ).into_response()
    }
}


// custom extractors to turn axums rejections into our own API errors

/// Wrapper around [`axum::extract::Path`] that turns rejections into Maloja Errors
pub(super) struct Path<T>(pub T);

impl<S, T> FromRequestParts<S> for Path<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = (StatusCode, Json<APIErrorBody>);

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match axum::extract::Path::<T>::from_request_parts(parts, state).await {
            Ok(value) => Ok(Self(value.0)),

            Err(rejection) => {
                let (status, body) = match rejection {
                    PathRejection::FailedToDeserializePathParams(inner) => {
                        let status = StatusCode::BAD_REQUEST;
                        let kind = inner.kind();
                        let description = match kind {
                            ErrorKind::ParseErrorAtKey { key, .. } => {
                                format!("Key <{}> could not be parsed", key)
                            }
                            _ => "Parameters could not be parsed".to_string(),
                        };
                        (
                            status,
                            APIErrorBody {
                                error_type: "RequestParamsParseError",
                                description: description.to_string(),
                            },
                        )
                    }
                    PathRejection::MissingPathParams(_error) => (
                        StatusCode::BAD_REQUEST,
                        APIErrorBody {
                            error_type: "RequestParamsParseError",
                            description: "Missing path parameters".to_string(),
                        },
                    ),
                    _ => (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        APIErrorBody {
                            error_type: "RequestParamsParseError",
                            description: "Unknown error while parsing path parameters".to_string(),
                        },
                    ),
                };

                Err((status, Json(body)))
            }
        }
    }
}

/// Wrapper around [`axum::extract::Query`] that turns rejections into Maloja Errors
pub(super) struct Query<T>(pub T);

impl<S, T> FromRequestParts<S> for Query<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = (StatusCode, Json<APIErrorBody>);

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match axum::extract::Query::<T>::from_request_parts(parts, state).await {
            Ok(value) => Ok(Self(value.0)),
            Err(rejection) => {
                match rejection {
                    QueryRejection::FailedToDeserializeQueryString(e) => {
                        Err((StatusCode::BAD_REQUEST, Json(APIErrorBody {
                            error_type: "QueryParamsParseError",
                            description: e.body_text(),
                        })))
                    },
                    _ => Err((StatusCode::INTERNAL_SERVER_ERROR, Json(APIErrorBody {
                        error_type: "QueryParamsParseError",
                        description: "Unknown error while parsing query params".to_string(),
                    })))
                }
            }
        }
    }
}

pub(super) async fn notfound() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(APIErrorBody {
            error_type: "InvalidEndpoint",
            description: "Endpoint does not exist in this API.".to_string(),
        }),
    )
        .into_response()
}