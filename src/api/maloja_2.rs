mod errors;
mod transform;

use crate::api::ScrobbleAPI;
use crate::configuration::app_state::AppState;
use crate::database::repository::auth::types::MalojaToken;
use crate::uri::{
    PathEntity, QueryLimitAlbum, QueryLimitArtist, QueryLimitTrack, QueryPagination,
    QueryTimerange, QueryTimesteps,
};
use axum::Json;
use axum::extract::{State};
use axum::http::StatusCode;
use axum::routing::any;
use axum_extra::TypedHeader;
use axum_extra::headers::Authorization as AuthorizationHeader;
use axum_extra::headers::authorization::Bearer;
use maloja_dto::api::v2::get::{
    Album, Artist, ArtistContext, ChartsEntry as APIChartsEntry, Paginated,
    PerformanceEntry as APIPerformanceEntry, PulseEntry as APIPulseEntry, Scrobble,
    TopEntry as APITopEntry, Track,
};
use maloja_dto::api::v2::post::{
    ScrobbleWrite,
};
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use crate::api::maloja_2::errors::{notfound, APIErrorBody, APIError, Path, Query};

pub const API: ScrobbleAPI =
    ScrobbleAPI { prefix: "/maloja_2", tag: "Maloja v2", register: register_routes };

fn register_routes(mut router: OpenApiRouter<AppState>) -> OpenApiRouter<AppState> {
    router = router
        .routes(routes!(info_artist))
        .routes(routes!(info_track))
        .routes(routes!(info_album))
        .routes(routes!(charts_tracks))
        .routes(routes!(charts_artists))
        .routes(routes!(charts_albums))
        .routes(routes!(scrobbles))
        .routes(routes!(pulse))
        .routes(routes!(performance))
        .routes(routes!(submit_scrobbles))
        //.fallback(notfound); // TODO: https://github.com/tokio-rs/axum/issues/3138 // will be in 0.9!
        .route("/{*rest}", any(notfound));
    router
}

// UTOIPA STUFF

#[derive(OpenApi)]
#[openapi(
    paths(
        charts_tracks,
        charts_artists,
        charts_albums,
        info_artist,
        info_album,
        info_track,
        scrobbles,
        pulse,
        performance,
        submit_scrobbles,
    ),
    info(title = "Maloja API", version = "2"),
    components(schemas(Scrobble, Track, Artist, Album)),
    modifiers(&ApiKeyAuth),
)]
pub struct ApiDoc;

struct ApiKeyAuth;

impl Modify for ApiKeyAuth {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "api_key",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("mlj_")
                    .description(Some("An API Key generated from the admin interface."))
                    .build(),
            ),
        );
        // dont document this for now, but it should be allowed
        // components.add_security_scheme(
        //     "logged_in",
        //     SecurityScheme::ApiKey(
        //         ApiKey::Cookie(
        //             ApiKeyValue::with_description(
        //                 "session", "Your session cookie. If you're logged in, you do not need to set anything as this will be send with every request."
        //             )
        //         )
        //     )
        // );
    }
}

// THE ENDPOINTS

#[utoipa::path(
    get,
    path = "/artist/{id}",
    params(PathEntity),
    responses(
        (status = OK, body = Artist, description = "Successful request"),
        (status = NOT_FOUND, body = inline(APIErrorBody), description = "Artist ID does not exist in database"),
        (status = INTERNAL_SERVER_ERROR, body = inline(APIErrorBody), description = "Server error while handling the request"),
    )
)]
async fn info_artist(
    State(state): State<AppState>,
    Path(params_path): Path<PathEntity>,
) -> Result<(StatusCode, Json<Artist>), APIError> {
    let result = state.db.artist_info(params_path.id).await?;
    Ok((StatusCode::OK, Json(result.into())))
}

#[utoipa::path(
    get,
    path = "/track/{id}",
    params(PathEntity),
    responses(
        (status = OK, body = Track, description = "Successful request"),
        (status = NOT_FOUND, body = inline(APIErrorBody), description = "Track ID does not exist in database"),
        (status = INTERNAL_SERVER_ERROR, body = inline(APIErrorBody), description = "Server error while handling the request"),
    )
)]
async fn info_track(
    State(state): State<AppState>,
    Path(params_path): Path<PathEntity>,
) -> Result<(StatusCode, Json<Track>), APIError> {
    let result = state.db.track_info(params_path.id).await?;
    Ok((StatusCode::OK, Json(result.into())))
}

#[utoipa::path(
    get,
    path = "/album/{id}",
    params(PathEntity),
    responses(
        (status = OK, body = Album, description = "Successful request"),
        (status = NOT_FOUND, body = inline(APIErrorBody), description = "Album ID does not exist in database"),
        (status = INTERNAL_SERVER_ERROR, body = inline(APIErrorBody), description = "Server error while handling the request"),
    )
)]
async fn info_album(
    State(state): State<AppState>,
    Path(params_path): Path<PathEntity>,
) -> Result<(StatusCode, Json<Album>), APIError> {
    let result = state.db.album_info(params_path.id).await?;
    Ok((StatusCode::OK, Json(result.into())))
}

#[utoipa::path(
    get,
    path = "/charts_tracks",
    params(QueryTimerange, QueryLimitArtist, QueryLimitAlbum, QueryPagination),
    responses(
        (status = OK, body = inline(Paginated<APIChartsEntry<Track>>), description = "Successful request"),
        (status = BAD_REQUEST, body = inline(APIErrorBody), description = "Error in request"),
        (status = INTERNAL_SERVER_ERROR, body = inline(APIErrorBody), description = "Server error while handling the request"),
    )
)]
async fn charts_tracks(
    State(state): State<AppState>,
    Query(params_time): Query<QueryTimerange>,
    Query(params_limit_artist): Query<QueryLimitArtist>,
    Query(params_limit_album): Query<QueryLimitAlbum>,
    Query(params_pagination): Query<QueryPagination>,
) -> Result<(StatusCode, Json<Paginated<APIChartsEntry<Track>>>), APIError> {
    let timerange = params_time.to_timerange()?;
    let artist_id = params_limit_artist.to_artist_id();
    let album_id = params_limit_album.to_album_id();
    let tracks = state.db.charts_tracks(&timerange, artist_id, album_id).await?;
    let tracks_api = tracks.into_iter().map(|t| t.into()).collect();
    let paginated = params_pagination.paginate_results(tracks_api);
    Ok((StatusCode::OK, Json(paginated)))
}

#[utoipa::path(
    get,
    path = "/charts_artists",
    params(QueryTimerange, QueryPagination),
    responses(
        (status = OK, body = inline(Paginated<APIChartsEntry<Artist>>), description = "Successful request"),
        (status = BAD_REQUEST, body = inline(APIErrorBody), description = "Error in request"),
        (status = INTERNAL_SERVER_ERROR, body = inline(APIErrorBody), description = "Server error while handling the request"),
    )
)]
async fn charts_artists(
    State(state): State<AppState>,
    Query(params_time): Query<QueryTimerange>,
    Query(params_pagination): Query<QueryPagination>,
) -> Result<(StatusCode, Json<Paginated<APIChartsEntry<Artist>>>), APIError> {
    let timerange = params_time.to_timerange()?;
    let artists = state.db.charts_artists(&timerange).await?;
    let artists_api = artists.into_iter().map(|a| a.into()).collect();
    let paginated = params_pagination.paginate_results(artists_api);
    Ok((StatusCode::OK, Json(paginated)))
}

#[utoipa::path(
    get,
    path = "/charts_albums",
    params(QueryTimerange, QueryLimitArtist, QueryPagination),
    responses(
        (status = OK, body = inline(Paginated<APIChartsEntry<Album>>), description = "Successful request"),
        (status = BAD_REQUEST, body = inline(APIErrorBody), description = "Error in request"),
        (status = INTERNAL_SERVER_ERROR, body = inline(APIErrorBody), description = "Server error while handling the request"),
    )
)]
async fn charts_albums(
    State(state): State<AppState>,
    Query(params_time): Query<QueryTimerange>,
    Query(params_limit_artist): Query<QueryLimitArtist>,
    Query(params_pagination): Query<QueryPagination>,
) -> Result<(StatusCode, Json<Paginated<APIChartsEntry<Album>>>), APIError> {
    let timerange = params_time.to_timerange()?;
    let artist_id = params_limit_artist.to_artist_id();
    let albums = state.db.charts_albums(&timerange, artist_id).await?;
    let albums_api = albums.into_iter().map(|a| a.into()).collect();
    let paginated_albums = params_pagination.paginate_results(albums_api);
    Ok((StatusCode::OK, Json(paginated_albums)))
}

#[utoipa::path(
    get,
    path = "/scrobbles",
    params(QueryTimerange, QueryLimitArtist, QueryLimitAlbum, QueryLimitTrack, QueryPagination),
    responses(
        (status = OK, body = inline(Paginated<Scrobble>), description = "Successful request"),
        (status = BAD_REQUEST, body = inline(APIErrorBody), description = "Error in request"),
        (status = INTERNAL_SERVER_ERROR, body = inline(APIErrorBody), description = "Server error while handling the request"),
    )
)]
async fn scrobbles(
    State(state): State<AppState>,
    Query(params_time): Query<QueryTimerange>,
    Query(params_limit_artist): Query<QueryLimitArtist>,
    Query(params_limit_album): Query<QueryLimitAlbum>,
    Query(params_limit_track): Query<QueryLimitTrack>,
    Query(params_pagination): Query<QueryPagination>,
) -> Result<(StatusCode, Json<Paginated<Scrobble>>), APIError> {
    let timerange = params_time.to_timerange()?;
    let artist_id = params_limit_artist.to_artist_id();
    let album_id = params_limit_album.to_album_id();
    let track_id = params_limit_track.to_track_id();
    let scrobbles = state.db.scrobbles(&timerange, artist_id, album_id, track_id, true).await?;
    let scrobbles_api = scrobbles.into_iter().map(|s| s.into()).collect();
    let paginated_scrobbles = params_pagination.paginate_results(scrobbles_api);
    Ok((StatusCode::OK, Json(paginated_scrobbles)))
}

#[utoipa::path(
    get,
    path = "/pulse",
    params(QueryTimerange, QueryTimesteps, QueryLimitArtist, QueryLimitAlbum, QueryLimitTrack, QueryPagination),
    responses(
        (status = OK, body = inline(Paginated<APIPulseEntry>), description = "Successful request"),
        (status = BAD_REQUEST, body = inline(APIErrorBody), description = "Error in request"),
        (status = INTERNAL_SERVER_ERROR, body = inline(APIErrorBody), description = "Server error while handling the request"),
    )
)]
async fn pulse(
    State(state): State<AppState>,
    Query(params_time): Query<QueryTimerange>,
    Query(params_timesteps): Query<QueryTimesteps>,
    Query(params_limit_artist): Query<QueryLimitArtist>,
    Query(params_limit_album): Query<QueryLimitAlbum>,
    Query(params_limit_track): Query<QueryLimitTrack>,
    Query(params_pagination): Query<QueryPagination>,
) -> Result<(StatusCode, Json<Paginated<APIPulseEntry>>), APIError> {
    let timerange = params_time.to_timerange()?;
    let subranges = timerange.get_subranges(params_timesteps.to_rangetype()?);
    let artist_id = params_limit_artist.to_artist_id();
    let album_id = params_limit_album.to_album_id();
    let track_id = params_limit_track.to_track_id();

    let result = state.db.pulse(subranges, artist_id, album_id, track_id).await?;
    let result_api = result.into_iter().map(|e| e.into()).collect();
    let paginated_pulse = params_pagination.paginate_results(result_api);
    Ok((StatusCode::OK, Json(paginated_pulse)))
}

#[utoipa::path(
    get,
    path = "/performance",
    params(QueryTimerange, QueryTimesteps, QueryLimitArtist, QueryLimitAlbum, QueryLimitTrack, QueryPagination),
    responses(
        (status = OK, body = inline(Paginated<APIPerformanceEntry>), description = "Successful request"),
        (status = BAD_REQUEST, body = inline(APIErrorBody), description = "Error in request"),
        (status = INTERNAL_SERVER_ERROR, body = inline(APIErrorBody), description = "Server error while handling the request"),
    )
)]
async fn performance(
    State(state): State<AppState>,
    Query(params_time): Query<QueryTimerange>,
    Query(params_timesteps): Query<QueryTimesteps>,
    Query(params_limit_artist): Query<QueryLimitArtist>,
    Query(params_limit_album): Query<QueryLimitAlbum>,
    Query(params_limit_track): Query<QueryLimitTrack>,
    Query(params_pagination): Query<QueryPagination>,
) -> Result<(StatusCode, Json<Paginated<APIPerformanceEntry>>), APIError> {
    let timerange = params_time.to_timerange()?;
    let subranges = timerange.get_subranges(params_timesteps.to_rangetype()?);
    let artist_id = params_limit_artist.to_artist_id();
    let album_id = params_limit_album.to_album_id();
    let track_id = params_limit_track.to_track_id();

    let result = state.db.performance(subranges, artist_id, album_id, track_id).await?;
    let result_api = result.into_iter().map(|e| e.into()).collect();
    let paginated_performance = params_pagination.paginate_results(result_api);
    Ok((StatusCode::OK, Json(paginated_performance)))
}

#[utoipa::path(
    post,
    path = "/scrobble",
    request_body = Vec<ScrobbleWrite>,
    responses(
        (status = OK, body = inline(Vec<Scrobble>), description = "Successful scrobble"),
        (status = BAD_REQUEST, body = inline(APIErrorBody), description = "Error in request"),
        (status = INTERNAL_SERVER_ERROR, body = inline(APIErrorBody), description = "Server error while handling the request"),
    ),
    security(
        ("api_key" = [])
    )
)]
async fn submit_scrobbles(
    State(state): State<AppState>,
    TypedHeader(AuthorizationHeader(api_key)): TypedHeader<AuthorizationHeader<Bearer>>,
    Json(scrobbles): Json<Vec<ScrobbleWrite>>,
) -> Result<(StatusCode, Json<Vec<Scrobble>>), APIError> {
    // auth
    let token = MalojaToken::from_str(api_key.token())?;
    let auth = state.db.authenticate_apikey(token).await?;

    let writes = scrobbles.into_iter().map(|w| w.into()).collect();
    let result = state.db.submit_scrobbles(writes, true, true, &(&auth).try_into()?).await?;
    let result_reads = state.db.get_scrobbles_reads_from_creation_map(result).await?;
    let result_api = result_reads.into_iter().map(|s| s.into()).collect();
    Ok((StatusCode::OK, Json(result_api)))
}