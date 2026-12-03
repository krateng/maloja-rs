use crate::api::ScrobbleAPI;
use crate::configuration::app_state::AppState;
use crate::database::errors::MalojaError;
use crate::database::repository::auth::types::MalojaToken;
use crate::entity::{
    AlbumRead, AlbumWrite, ArtistRead, ArtistReadContext, ArtistWriteContext, ScrobbleRead,
    ScrobbleWrite as InternalScrobbleWrite, TrackRead, TrackWrite,
};
use axum::extract::State;
use axum::http::StatusCode;
use axum::{Json, http};
use axum_extra::extract::Query;
use maloja_dto::api::v1::{
    ResponseError, ResponseErrorType, ResponseStatusFailed, ResponseStatusSucceeded, ResponseTrack,
    ResponseWarning, ResponseWarningOrErrorValue, ResponseWarningType, ScrobbleResponse,
    ScrobbleResponseError, ScrobbleResponseSuccess, SubmitScrobble,
};
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

pub const API: ScrobbleAPI = ScrobbleAPI {
    prefix: "/maloja_1",
    tag: "Maloja v1 (Compatibility)",
    register: register_routes,
};

fn register_routes(mut router: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    router = router.routes(routes!(scrobble));
    router
}

#[derive(OpenApi)]
#[openapi(paths(scrobble), info(title = "Maloja API", version = "1 (Partial implementation)"))]
pub struct ApiDoc;

#[utoipa::path(
    post,
    path = "/scrobble",
    params(SubmitScrobble),
    responses(
        (status = OK, body = inline(ScrobbleResponseSuccess), description = "Successful request"),
        (status = BAD_REQUEST, body = inline(ScrobbleResponseError), description = "Error while scrobbling"),
    )
)]
async fn scrobble(
    State(state): State<AppState>,
    Query(scrobble): Query<SubmitScrobble>,
) -> (StatusCode, Json<ScrobbleResponse>) {
    let fix = !scrobble.no_fix;

    let result: Result<_, MalojaError> = async {
        let api_key = MalojaToken::from_str(&scrobble.apikey)?;
        let auth = state.db.authenticate_apikey(api_key).await?;
        let scrobble: InternalScrobbleWrite = scrobble.into();
        let permit = (&auth).try_into()?;
        let map = state.db.submit_scrobbles(vec![scrobble], true, fix, &permit).await?;
        let result = state.db.get_scrobbles_reads_from_creation_map(map).await?;
        let only_scrobble = result.into_iter().next().ok_or(MalojaError::DatabaseError {
            message: "Successful scrobble did not return data".to_string(),
        })?;
        Ok(only_scrobble)
    }
    .await;

    match result {
        Ok(scrobble) => {
            let artists = scrobble.track.artists.into_iter().map(|a| a.name).collect::<Vec<_>>();
            let title = scrobble.track.title;
            let response = ScrobbleResponseSuccess {
                status: ResponseStatusSucceeded::Success,
                track: ResponseTrack { artists: artists.clone(), title: title.clone() },
                desc: format!("Scrobbled {} by {}", title, artists.join(", ")),
                warnings: Some(vec![ResponseWarning {
                    warning_type: ResponseWarningType::DeprecatedApi,
                    value: None,
                    desc: "The Maloja v1 API is deprecated. Consider switching to the v2 API."
                        .to_string(),
                }]),
            };
            (StatusCode::OK, Json(ScrobbleResponse::Success(response)))
        }
        Err(e) => return_error(Some(e)),
    }
}

fn return_error(err: Option<MalojaError>) -> (StatusCode, Json<ScrobbleResponse>) {
    let response = ScrobbleResponseError {
        status: ResponseStatusFailed::Error,
        error: ResponseError {
            error_type: ResponseErrorType::UnknownPleaseUpgrade,
            value: err.map(|e| ResponseWarningOrErrorValue::Single(e.to_string())) ,
            desc: "This legacy endpoint can no longer give detailed information on errors. Please use the new endpoint /apis/maloja_v2/submit_scrobbles".to_string(),
        }
    };
    (StatusCode::BAD_REQUEST, Json(ScrobbleResponse::Error(response)))
}

impl From<SubmitScrobble> for InternalScrobbleWrite {
    fn from(value: SubmitScrobble) -> Self {
        InternalScrobbleWrite {
            timestamp: value.time,
            track: TrackWrite {
                id: None,
                title: Some(value.title),
                artists: value.artists.map(|va| {
                    va.into_iter()
                        .map(|a| ArtistWriteContext {
                            id: None,
                            name: Some(a),
                            alias: None,
                            primary: true,
                            mbid: None,
                            spotify_id: None,
                        })
                        .collect()
                }),
                track_length: value.length,
                album: value.album.map(|a| AlbumWrite {
                    id: None,
                    album_title: Some(a),
                    album_artists: value.album_artists.map(|va| {
                        va.into_iter()
                            .map(|a| ArtistWriteContext {
                                id: None,
                                name: Some(a),
                                alias: None,
                                primary: true,
                                mbid: None,
                                spotify_id: None,
                            })
                            .collect()
                    }),
                    mbid: None,
                    spotify_id: None,
                }),
                mbid: None,
                spotify_id: None,
            },
            listen_duration: value.duration,
        }
    }
}
