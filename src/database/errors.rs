use axum::extract::path::ErrorKind;
use axum::extract::rejection::{PathRejection, QueryRejection};
use image::ImageError;
use reqwest::StatusCode;
use serde::Serialize;
use std::path::PathBuf;
use strum::Display;
use url::Url;

#[derive(Debug, Serialize, Clone, Display)]
pub enum MalojaError {
    /// Artist with that ID does not exist in Database
    ArtistNotFound { id: u32 },
    /// Track with that ID does not exist in Database
    TrackNotFound { id: u32 },
    /// Album with that ID does not exist in Database
    AlbumNotFound { id: u32 },
    /// Meta Entity with that ID does not exist in Database
    EntityNotFound { id: u32 },
    /// A field needed to complete the entity submission was not provided
    MissingField { field: String },
    /// Could not connect to the Database
    DatabaseConnectionError { message: String },
    /// Error in a Database Operation
    #[strum(to_string = "Database Error: {message}")]
    DatabaseError { message: String, sql_err: Option<String> },
    /// Error while interacting with the filesystem
    FilesystemError { message: String, path: Option<PathBuf> },
    /// User input could not be read into a valid internal object
    ParseError { message: String },
    /// Image handling error
    ImageError { message: String },
    /// Generic Server error - likely bug!
    InternalError { message: String },
    /// Time-related error that was not caused by incorrect user input
    TimeError { message: String },
    /// Query string does not resolve to a valid query
    QueryError { message: String },
    /// Invalid Authentication / Not authenticated
    AuthError { message: String },
    /// Action not permitted with this authentication
    PermissionError { message: String },
    /// Invalid Password
    PasswordError,
    /// Third party server with missing configuration
    ThirdPartyConfigError { missing_fields: Vec<String> },
    /// Error when interacting with third party server
    ThirdPartyUpstreamError { message: String, url: Option<Url> },
    /// Third party connector needed a blocked domain
    #[strum(to_string = "Domain of {url} not on allowlist")]
    ThirdPartyDomainPermissionError { url: Url },
}

impl std::error::Error for MalojaError {}

impl From<sea_orm::DbErr> for MalojaError {
    fn from(e: sea_orm::DbErr) -> Self {
        MalojaError::DatabaseError {
            message: e.to_string(),
            sql_err: e.sql_err().map(|e| e.to_string()),
        }
    }
}

// TEMPORARY:
impl From<std::io::Error> for MalojaError {
    fn from(e: std::io::Error) -> Self {
        MalojaError::FilesystemError { message: e.to_string(), path: None }
    }
}
impl From<serde_json::Error> for MalojaError {
    fn from(e: serde_json::Error) -> Self {
        MalojaError::ParseError { message: e.to_string() }
    }
}

impl From<axum::extract::multipart::MultipartError> for MalojaError {
    fn from(e: axum::extract::multipart::MultipartError) -> Self {
        MalojaError::ParseError { message: e.to_string() }
    }
}

impl From<reqwest::Error> for MalojaError {
    fn from(e: reqwest::Error) -> Self {
        MalojaError::ThirdPartyUpstreamError { message: e.to_string(), url: e.url().cloned() }
    }
}

impl From<image::ImageError> for MalojaError {
    fn from(e: ImageError) -> Self {
        MalojaError::ImageError { message: e.to_string() }
    }
}

pub struct OutFacingErrorInfo {
    pub http_code: StatusCode,
    pub short_name: &'static str,
    pub description: String,
}

impl MalojaError {
    pub fn info(&self) -> OutFacingErrorInfo {
        let (code, name, desc) = match self {
            MalojaError::ArtistNotFound { id } => {
                (StatusCode::NOT_FOUND, "ArtistNotFound", format!("No artist found for ID {}", id))
            }
            MalojaError::TrackNotFound { id } => {
                (StatusCode::NOT_FOUND, "TrackNotFound", format!("No track for ID {}", id))
            }
            MalojaError::AlbumNotFound { id } => {
                (StatusCode::NOT_FOUND, "AlbumNotFound", format!("No album for ID {}", id))
            }
            MalojaError::EntityNotFound { id } => {
                (StatusCode::NOT_FOUND, "EntityNotFound", format!("No entity for ID {}", id))
            }
            MalojaError::MissingField { field } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "MissingField",
                format!("Missing field: {}", field),
            ),
            MalojaError::DatabaseConnectionError { message } => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "DatabaseConnectionError",
                format!("{}", message),
            ),
            MalojaError::DatabaseError { message, sql_err } => {
                (StatusCode::INTERNAL_SERVER_ERROR, "DatabaseError", format!("{}", message))
            }
            MalojaError::FilesystemError { message, path } => {
                (StatusCode::INTERNAL_SERVER_ERROR, "FilesystemError", format!("{}", message))
            }
            MalojaError::ParseError { message } => {
                (StatusCode::BAD_REQUEST, "ParseError", format!("{}", message))
            }
            MalojaError::ImageError { message } => {
                (StatusCode::INTERNAL_SERVER_ERROR, "ImageError", format!("{}", message))
            }
            MalojaError::InternalError { message } => {
                (StatusCode::INTERNAL_SERVER_ERROR, "InternalError", format!("{}", message))
            }
            MalojaError::TimeError { message } => {
                (StatusCode::INTERNAL_SERVER_ERROR, "TimeError", format!("{}", message))
            }
            MalojaError::QueryError { message } => {
                (StatusCode::BAD_REQUEST, "QueryError", format!("{}", message))
            }
            MalojaError::AuthError { message } => {
                (StatusCode::UNAUTHORIZED, "AuthError", format!("{}", message))
            }
            MalojaError::PermissionError { message } => {
                (StatusCode::FORBIDDEN, "PermissionError", format!("{}", message))
            }
            MalojaError::PasswordError => {
                (StatusCode::UNPROCESSABLE_ENTITY, "PasswordError", format!("Invalid Password"))
            }
            MalojaError::ThirdPartyConfigError { missing_fields } => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "ThirdPartyConfigError",
                format!("Missing Fields: {}", missing_fields.join(",")),
            ),
            MalojaError::ThirdPartyUpstreamError { message, url } => {
                (StatusCode::BAD_GATEWAY, "ThirdPartyUpstreamError", format!("{}", message))
            }
            MalojaError::ThirdPartyDomainPermissionError { url } => (
                StatusCode::FORBIDDEN,
                "ThirdPartyDomainPermissionError",
                format!(
                    "Tried to connect to {} which is not on the domain allow list",
                    url.to_string()
                ),
            ),
        };

        OutFacingErrorInfo { http_code: code, short_name: name, description: desc }
    }
}

// produce shared info objects from axum extractors too, to let web server and api reuse it

pub fn info_from_query_rejection(rejection: QueryRejection) -> OutFacingErrorInfo {
    match rejection {
        QueryRejection::FailedToDeserializeQueryString(e) => OutFacingErrorInfo {
            http_code: StatusCode::BAD_REQUEST,
            short_name: "QueryParseError",
            description: e.body_text(),
        },
        _ => OutFacingErrorInfo {
            http_code: StatusCode::INTERNAL_SERVER_ERROR,
            short_name: "QueryParseError",
            description: "Unknown error while parsing query params".to_string(),
        },
    }
}
pub fn info_from_path_rejection(rejection: PathRejection) -> OutFacingErrorInfo {
    match rejection {
        PathRejection::FailedToDeserializePathParams(inner) => match inner.kind() {
            ErrorKind::ParseErrorAtKey { key, .. } => OutFacingErrorInfo {
                http_code: StatusCode::BAD_REQUEST,
                short_name: "PathParseError",
                description: format!("Key <{}> could not be parsed", key),
            },
            _ => OutFacingErrorInfo {
                http_code: StatusCode::BAD_REQUEST,
                short_name: "PathParseError",
                description: "Parameters could not be parsed".to_string(),
            },
        },
        PathRejection::MissingPathParams(_error) => OutFacingErrorInfo {
            http_code: StatusCode::BAD_REQUEST,
            short_name: "PathParseError",
            description: "Missing path parameters".to_string(),
        },
        _ => OutFacingErrorInfo {
            http_code: StatusCode::INTERNAL_SERVER_ERROR,
            short_name: "PathParseError",
            description: "Unknown error while parsing path parameters".to_string(),
        },
    }
}
