use axum::body::Body;
use axum::extract::{State, Path, Request};
use axum::http::header;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::headers::HeaderValue;
use tower::ServiceExt;
use tower_http::services::ServeFile;
use crate::AppState;
use crate::database::repository::media::ImageResult;
use crate::entity::{Artist, EntityWithArtwork};
use crate::entity::artist::Entity;
use crate::uri::PathEntity;

// generic links from template

pub async fn serve_media_for_entity<T: EntityWithArtwork>(
    State(state): State<AppState>,
    Path(params_path): Path<PathEntity>,
) -> Response {
    let entity_id = params_path.id;
    let artwork_id = state.db.get_artwork_for_entity::<T>(entity_id).await.unwrap();
    Redirect::temporary(&format!("/media/{}", artwork_id)).into_response()
}

// resolved link to the media item

pub async fn serve_media(
    State(state): State<AppState>,
    Path(params_path): Path<PathEntity>,
    req: Request,
) -> Response {
    let artwork_id = params_path.id;
    let artwork_result = state.db.resolve_artwork(artwork_id).await.unwrap();
    match artwork_result {
        ImageResult::Remote(url) => {
            // cache if desired? or leave that to the repo func
            Redirect::permanent(url.as_ref()).into_response()
        },
        ImageResult::RemoteCached(file_id, url) => {
            // ignore cache for now
            Redirect::permanent(url.as_ref()).into_response()
        },
        ImageResult::LocalImage(file_id) => {
            let filename = file_id.to_filename();
            let path = state.folders.get_subfolders().local_images.join(filename);
            let mut response = ServeFile::new(path)
                .oneshot(req).await.expect("TODO")
                .map(Body::new);

            response.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable")
            );
            response
        },
        ImageResult::Placeholder => {
            todo!()
        }
    }
}