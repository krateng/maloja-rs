use axum::body::{Body, Bytes};
use axum::Extension;
use axum::extract::{State, Path, Request, Multipart};
use axum::http::header;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::headers::HeaderValue;
use sea_orm::Iden;
use tower::ServiceExt;
use tower_http::services::ServeFile;
use crate::AppState;
use crate::database::errors::MalojaError;
use crate::database::repository::auth::auth_check::Authorization;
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
    if let Some(artwork_id) = artwork_id {
        let mut response = Redirect::temporary(&format!("/media/{}", artwork_id)).into_response();
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            // since an upload redirects and should get the new one immediately
            // we could think about rendering templates with known media ids right away if they dont need
            // to be fetched, but this is gonna become messy quickly
            HeaderValue::from_static("public, max-age=5")
        );
        response
    }
    else {
        let mut response = Redirect::temporary(T::PLACEHOLDER_PATH).into_response();
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=3600")
        );
        response
    }
    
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

pub async fn upload_media<T: EntityWithArtwork>(
    State(state): State<AppState>,
    Extension(auth): Extension<Authorization>,
    Path(params_path): Path<PathEntity>,
    mut multipart: Multipart,
) -> Result<Response, MalojaError> {
    let entity_id = params_path.id;
    let mut image: Option<Bytes> = None;

    while let Some(field) = multipart
        .next_field().await?
    {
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