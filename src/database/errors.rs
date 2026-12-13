use image::ImageError;
use serde::Serialize;
use std::path::PathBuf;
use strum::{Display, EnumString};
use url::Url;

#[derive(Debug, Serialize, Clone, EnumString, Display)]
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
