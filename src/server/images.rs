use crate::AppState;
use crate::database::repository::auth::auth_check::Authorization;
use crate::database::repository::media::ImageResult;
use crate::entity::EntityWithArtwork;
use crate::images as image_handler;
use crate::uri::PathEntity;
use axum::Extension;
use axum::body::{Body, Bytes};
use axum::extract::{Multipart, Request, State, Path as UnwrappedPath};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::headers::HeaderValue;
use reqwest::header::HeaderName;
use tower::ServiceExt;
use tower_http::services::ServeFile;
use crate::database::errors::MalojaError;
use crate::server::error::{FileServeError, WebError};
use super::error::{Query, Path};

// we use unwrappedpath for the file serve endpoints to not return html error pages on failure
// not worth it to implement own extractors for that when all we need is the http status and axum
// already provides some basic text

// generic links from template
pub async fn serve_media_for_entity<T: EntityWithArtwork>(
    State(state): State<AppState>,
    UnwrappedPath(params_path): UnwrappedPath<PathEntity>,
) -> Result<Response, FileServeError> {
    let entity_id = params_path.id;
    let artwork_id = image_handler::get_artwork_for_entity::<T>(entity_id, &state).await.unwrap();
    if let Some(artwork_id) = artwork_id {
        let mut response = Redirect::temporary(&format!("/media/{}", artwork_id)).into_response();
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            // since an upload redirects and should get the new one immediately
            // we could think about rendering templates with known media ids right away if they dont need
            // to be fetched, but this is gonna become messy quickly
            HeaderValue::from_static("public, max-age=5"),
        );
        Ok(response)
    } else {
        let mut response = Redirect::temporary(T::PLACEHOLDER_PATH).into_response();
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=5"));
        Ok(response)
    }
}

// resolved link to the media item
pub async fn serve_media(
    State(state): State<AppState>,
    UnwrappedPath(params_path): UnwrappedPath<PathEntity>,
    req: Request,
) -> Result<Response, FileServeError> {
    let artwork_id = params_path.id;
    let artwork_result = state.db.resolve_artwork(artwork_id).await?;
    match artwork_result {
        // ignore cache for now
        ImageResult::Remote(url) => {
            // for now, only proxying is allowed
            // later maybe allow redirect and enable headers
            //Redirect::permanent(url.as_ref()).into_response()
            // for now we're creating a new client each time
            // and trust the DB url, no extra domain validation etc
            // maybe actually check the source and use its client?
            let upstream = reqwest::Client::new()
                .get(url.clone())
                .send()
                .await
                .map_err(|_| StatusCode::BAD_GATEWAY)
                .unwrap();
            let mut response = Response::builder().status(upstream.status());
            for name in [header::CONTENT_TYPE, header::CONTENT_LENGTH, header::ETAG] {
                if let Some(v) = upstream.headers().get(&name) {
                    response = response.header(name, v);
                }
            }
            response =
                response.header(HeaderName::from_static("x-image-original-url"), url.to_string());
            response = response.header(header::CACHE_CONTROL, "max-age=31536000");
            Ok(response
                .body(Body::from_stream(upstream.bytes_stream()))
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
                .unwrap())
        }
        ImageResult::RemoteCached(file_id, url) => {
            let filename = file_id.to_filename();
            let path = state.folders.get_subfolders().cached_images.join(filename);
            let mut response =
                ServeFile::new(path).oneshot(req).await.expect("TODO").map(Body::new);

            response.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
            response.headers_mut().insert(
                HeaderName::from_static("x-image-original-url"),
                HeaderValue::from_str(url.as_ref()).expect("What"),
            );
            Ok(response)
        }
        ImageResult::LocalImage(file_id) => {
            let filename = file_id.to_filename();
            let path = state.folders.get_subfolders().local_images.join(filename);
            let mut response =
                ServeFile::new(path).oneshot(req).await.expect("TODO").map(Body::new);

            response.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
            Ok(response)
        }
        ImageResult::NonExistenceCached => {
            // we shouldnt be here, this should never have been presented as a valid artwork item
            // for any entity
            Ok(StatusCode::NOT_FOUND.into_response())
        }
    }
}

pub async fn upload_media<T: EntityWithArtwork>(
    State(state): State<AppState>,
    Extension(auth): Extension<Authorization>,
    Path(params_path): Path<PathEntity>,
    mut multipart: Multipart,
) -> Result<Response, WebError> {
    let entity_id = params_path.id;
    let mut image: Option<Bytes> = None;

    while let Some(field) = multipart.next_field().await? {
        if let Some("image") = field.name() {
            image = Some(field.bytes().await?);
        }
    }
    if let Some(image) = image {
        crate::images::set_local_file::<T>(&state, entity_id, image, &(&auth).try_into()?).await?;
    }

    let url = format!("{}{}", T::INFO_URL, params_path.id);
    Ok(Redirect::to(&url).into_response())
}
