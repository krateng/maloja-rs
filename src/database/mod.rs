pub mod errors;
pub mod import;
pub mod repository;
mod transform;
pub mod views;

use crate::configuration::app_state::{AppState, ApplicationFolders};
use crate::database::errors::MalojaError;
use crate::database::repository::MalojaDB;
use crate::entity::{
    Artwork, Client, Login, MetaKey, Version, album::Entity as Album,
    album_artist::Entity as AlbumArtist, artist::Entity as Artist, scrobble::Entity as Scrobble,
    track::Entity as Track, track_artist::Entity as TrackArtist,
};
use import::import;
use itertools::Itertools;
use sea_orm::{
    ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbBackend, DbConn, EntityTrait,
    IntoActiveModel, Schema, Set, Statement, Update,
};
use std::path::PathBuf;
use unicode_normalization::UnicodeNormalization;

fn get_database_path(folders: &ApplicationFolders) -> PathBuf {
    folders.data.join("maloja.sqlite")
}

pub async fn init_db(state: &AppState) -> Result<(), MalojaError> {
    // we use a separate connection than the final appstate one that has access to repo methods!
    // TODO: why? is this just a leftover from when i didnt know wtf was going on?
    let connection = connect(&state.folders).await?;
    assert_eq!(connection.get_database_backend(), DbBackend::Sqlite);

    let version: String = connection
        .query_one_raw(Statement::from_string(
            sea_orm::DatabaseBackend::Sqlite,
            "SELECT sqlite_version();".to_owned(),
        ))
        .await?
        .unwrap()
        .try_get("", "sqlite_version()")?;

    log::info!("Using SQLite {}", version);

    log::info!("Checking Database schema...");
    create_tables(&connection).await?;

    // from here on out the normal db in the state so we have access to the repo
    log::info!("Updating database normalizations...");
    update_normalizations(&state.db).await?;

    log::info!("Checking imports...");
    match import(state).await {
        Ok((imported, failed)) => {
            log::info!("Imported {} files, failed {}.", imported, failed);
        }
        Err(e) => {
            log::error!("Failed to check for imports...");
            //return Err(e)
        }
    };

    Ok(())
}

/// This function should be called every time the database has been written to and is in a new consistent state
/// (so not after every single atomic write, but logical write operations)
pub fn mark_db_write() {
    // for the future
}

pub async fn connect(folders: &ApplicationFolders) -> Result<DatabaseConnection, MalojaError> {
    let db_file = get_database_path(folders).display().to_string();
    let db_string = format!("sqlite://{}?mode=rwc", db_file);
    let mut db_options = ConnectOptions::new(db_string);
    db_options.sqlx_logging(false);
    match Database::connect(db_options).await {
        Ok(conn) => {
            conn.execute_unprepared("PRAGMA foreign_keys = ON").await?;
            Ok(conn)
        }
        Err(e) => Err(MalojaError::DatabaseConnectionError { message: e.to_string() }),
    }
}

pub async fn create_tables(db: &DbConn) -> Result<(), MalojaError> {
    // TODO: proper migrations

    create_table(db, Scrobble).await?;
    create_table(db, Track).await?;
    create_table(db, Artist).await?;
    create_table(db, Album).await?;

    create_table(db, TrackArtist).await?;
    create_table(db, AlbumArtist).await?;

    create_table(db, Client).await?;
    create_table(db, Login).await?;

    create_table(db, Version).await?;

    create_table(db, Artwork).await?;

    Ok(())
}

async fn create_table<E: sea_orm::EntityTrait>(db: &DbConn, entity: E) -> Result<(), MalojaError> {
    let backend = db.get_database_backend();
    let schema = Schema::new(backend);
    let mut stmt = schema.create_table_from_entity(entity);
    stmt.if_not_exists();
    db.execute(&stmt).await?;
    for mut idx in schema.create_index_from_entity(entity) {
        idx.if_not_exists();
        db.execute(&idx).await?;
    }

    // TODO: STRICT types
    Ok(())
}

async fn update_normalizations(db: &MalojaDB) -> Result<bool, MalojaError> {
    if db.meta_key_outdated(MetaKey::NormalizationVersion).await? {
        let _updated = db.normalize_entities().await?;
        Ok(true)
    } else {
        Ok(false)
    }
}

const NORMALIZATION_VERSION: u32 = 2;

/// Shared function to normalize titles and names for the purpose of duplication detection
pub fn normalize_for_unique(input: &str) -> String {
    input.nfkc()
        .flat_map(char::to_lowercase)
        .nfkc()
        .map(|c| match c {
            '’' | 'ʼ' | '‘' | '`' | '´' => '\'',
            '‐' | '‑' | '‒' | '–' | '—' | '−' => '-',
            c => c,
        })
        .collect::<String>()
        .split_whitespace()
        .join(" ")
}
pub fn normalize_for_search(input: &str) -> String {
    input
        .nfd()
        .flat_map(char::to_lowercase)
        .nfd()
        .filter_map(|c| {
            match c {
                c if c.is_alphanumeric() || c.is_whitespace() => Some(c),
                // - and _ are separators. if i search for tang, wu-tan clan should be up
                // there
                '-' | '_' => Some(' '),
                // ( ) and stuff doesnt count as word separator for sorting
                // if its together like (G)I-DLE its kinda not a word and searching i-dle should
                // not rank it higher than any other appearance of idle
                // ok this is a bad example due to the rename but you get the point
                // same for /, 'da' does not rank K/DA ahead of badabingbadaboom or whatever
                _ => None,
            }
        })
        .collect::<String>()
        .split_whitespace()
        .join(" ")
}
