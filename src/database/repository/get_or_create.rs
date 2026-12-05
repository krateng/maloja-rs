use crate::configuration::rules::apply_track_rules;
use crate::database::errors::MalojaError;
use crate::database::repository::MalojaDB;
use crate::database::repository::auth::auth_check::{AttributedScrobblePermit, ScrobblePermit};
use crate::database::transform::writes_to_models::{
    album_write_to_model, artist_write_to_model, scrobble_write_to_model, track_write_to_model,
};
use crate::database::{mark_db_write, normalize_for_unique};
use crate::entity::album::UniqueAlbum;
use crate::entity::artist::UniqueArtist;
use crate::entity::track::UniqueTrack;
use crate::entity::{
    Album, AlbumActiveModel, AlbumArtist, AlbumArtistActiveModel, AlbumArtistModel, AlbumColumn,
    AlbumModel, AlbumWrite, Artist, ArtistActiveModel, ArtistColumn, ArtistModel, ArtistWrite,
    ArtistWriteContext, Scrobble, ScrobbleActiveModel, ScrobbleColumn, ScrobbleModel, ScrobbleRead,
    ScrobbleWrite, Track, TrackActiveModel, TrackArtist, TrackArtistActiveModel, TrackArtistModel,
    TrackColumn, TrackModel, TrackWrite,
};
use itertools::{Either, Itertools};
use log::debug;
use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::Expr;
use sea_orm::{
    ColumnTrait, DatabaseConnection, EntityTrait, NotSet, QueryFilter, TransactionSession,
    TransactionTrait,
};
use std::collections::{HashMap, HashSet};

/// How many entities should be inserted into the Database in one go
const BATCH_SIZE: usize = 2048;

// alrighty this time we're doing it organized from the start unlike the python monstrosity
// this is totally gonna work this time lmao
// link the relevant xkcd here

// These functions take the write with the already resolved IDs of the other entity needed to uniquely identify smth
// and return a full HashMap with IDs for the entities that already exist and None for the ones that don't

impl MalojaDB {
    #[allow(clippy::collapsible_else_if)]
    #[rustfmt::skip]
    async fn get_existing_artist_ids(&self, input: HashSet<UniqueArtist>) -> Result<HashMap<UniqueArtist, Option<u32>>, MalojaError> {

        let mut result: HashMap<UniqueArtist, Option<u32>> = input
            .into_iter().map(|u| (u, None)).collect();
        // if the user specified an entity by its ID, we just check if it exists
        // no other fields are checked
        let (ids, names_normalized): (HashSet<u32>, HashSet<String>) = result.iter().
            partition_map(|(u, _)| {
                match u {
                    UniqueArtist::ById(id) => Either::Left(*id),
                    UniqueArtist::ByInfo { normalized_name } => Either::Right(normalized_name.clone())
                }
            });

        let db_result: Vec<ArtistModel> = Artist::find()
            .filter(ArtistColumn::Id.is_in(ids))
            .all(&self.connection).await?;

        for artist in db_result {
            let identifier = UniqueArtist::ById(artist.id);
            result.insert(identifier, Some(artist.id));
        }

        let db_result: Vec<ArtistModel> = Artist::find()
            .filter(ArtistColumn::NameNormalized.is_in(names_normalized))
            .all(&self.connection).await?;

        for artist in db_result {
            let identifier = UniqueArtist::ByInfo {
                normalized_name: artist.name_normalized
            };
            result.insert(identifier, Some(artist.id));
        }

        Ok(result)
    }

    #[allow(clippy::collapsible_else_if)]
    #[rustfmt::skip]
    async fn get_existing_album_ids(&self, input: HashSet<UniqueAlbum>) -> Result<HashMap<UniqueAlbum, Option<u32>>, MalojaError> {

        let mut result: HashMap<UniqueAlbum, Option<u32>> = input
            .into_iter().map(|u| (u, None)).collect();
        // if the user specified an entity by its ID, we just check if it exists
        // no other fields are checked
        let (ids, titles_normalized): (HashSet<u32>, HashSet<String>) = result.iter().
            partition_map(|(u, _)| {
                match u {
                    UniqueAlbum::ById(id) => Either::Left(*id),
                    UniqueAlbum::ByInfo { normalized_title, .. } => Either::Right(normalized_title.clone())
                }
            });

        let db_result: Vec<AlbumModel> = Album::find()
            .filter(AlbumColumn::Id.is_in(ids))
            .all(&self.connection).await?;

        for album in db_result {
            let identifier = UniqueAlbum::ById(album.id);
            result.insert(identifier, Some(album.id));
        }

        // get all albums that fit in name
        // not elegant, but doing some quick rust filtering seems more reasonable than crazy db queries
        // this is a one user application after all
        let db_result: Vec<(AlbumModel, Vec<AlbumArtistModel>)> = Album::find()
            .filter(AlbumColumn::AlbumTitleNormalized.is_in(titles_normalized))
            .find_with_related(AlbumArtist)
            .all(&self.connection).await?;

        for (album, album_artists) in db_result {
            let identifier = UniqueAlbum::ByInfo {
                normalized_title: album.album_title_normalized,
                artist_ids: album_artists.iter().map(|x| x.artist_id).collect()
            };
            result.insert(identifier, Some(album.id));
        }
        Ok(result)
    }

    #[allow(clippy::collapsible_else_if)]
    #[rustfmt::skip]
    async fn get_existing_track_ids(&self, input: HashSet<UniqueTrack>) -> Result<HashMap<UniqueTrack, Option<u32>>, MalojaError> {

        let mut result: HashMap<UniqueTrack, Option<u32>> = input
            .into_iter().map(|u| (u, None)).collect();
        // if the user specified an entity by its ID, we just check if it exists
        // no other fields are checked
        let (ids, titles_normalized): (HashSet<u32>, HashSet<String>) = result.iter().
            partition_map(|(u, _)| {
                match u {
                    UniqueTrack::ById(id) => Either::Left(*id),
                    UniqueTrack::ByInfo { normalized_title, .. } => Either::Right(normalized_title.clone())
                }
            });

        let db_result: Vec<TrackModel> = Track::find()
            .filter(TrackColumn::Id.is_in(ids))
            .all(&self.connection).await?;

        for track in db_result {
            let identifier = UniqueTrack::ById(track.id);
            result.insert(identifier, Some(track.id));
        }

        // get all tracks that fit in name
        // not elegant, but doing some quick rust filtering seems more reasonable than crazy db queries
        // this is a one user application after all
        let db_result: Vec<(TrackModel, Vec<TrackArtistModel>)> = Track::find()
            .filter(TrackColumn::TitleNormalized.is_in(titles_normalized))
            .find_with_related(TrackArtist)
            .all(&self.connection).await?;

        for (track, track_artists) in db_result {
            let identifier = UniqueTrack::ByInfo {
                normalized_title: track.title_normalized,
                artist_ids: track_artists.iter().map(|x| x.artist_id).collect()
            };
            result.insert(identifier, Some(track.id));
        }
        Ok(result)
    }

    // These functions take the writes and resolve them all to IDs, either by matching or creating new

    #[allow(clippy::collapsible_else_if)]
    #[rustfmt::skip]
    async fn get_or_create_artists(&self, input: Vec<ArtistWrite>, _permit: &ScrobblePermit) -> Result<HashMap<ArtistWrite, u32>, MalojaError> {

        let map_to_unique: HashMap<ArtistWrite, UniqueArtist> = input.into_iter()
            .map(|write| {
                let unique = write.unique()?;
                Ok((write, unique))
            }).collect::<Result<HashMap<_, _>, MalojaError>>()?;

        type ArtistInfo = (ArtistWrite,);
        let mut unique_map: HashMap<UniqueArtist, (ArtistInfo, Option<u32>)> = map_to_unique
            .iter().map(|(write, unique)| (
                unique.clone(),
                (
                    (
                        write.clone(),
                    ),
                    None
                )
            )).collect();

        // fill in existing ones
        let unique_set: HashSet<UniqueArtist> = unique_map.keys().cloned().collect();
        let unique_result_map = self.get_existing_artist_ids(unique_set).await?;
        unique_result_map.into_iter().for_each(|(u, r)| {
            if let Some(id) = r {
                unique_map.get_mut(&u).expect("Uniques from result should be in the originally provided map").1 = Some(id);
            }
        } );

        // create inserts for all remaining ones
        let inserts: HashMap<UniqueArtist, (ArtistActiveModel, )> = unique_map
            .iter()
            .filter(|(_, (_, result))| result.is_none())
            .map(|(unique, ((artist, ), result))| {
                let mut model = artist_write_to_model(artist.clone());
                (unique.clone(), (model,))
            }).collect();

        // not as pretty as batch inserts, but to keep track of which model got which ID (sqlite doesnt guarantee order),
        // we do it all individually
        // using a txn should make the performance cost acceptable with sqlite, and we rarely insert lots of stuff
        // expect for the initial import
        let txn = self.connection.begin().await?;
        let amount_inserts = &inserts.len();
        for (unique, (insert, )) in inserts {
            let db_result = Artist::insert(insert).exec(&txn).await?;
            let artist_id = db_result.last_insert_id;
            unique_map.get_mut(&unique)
                .expect("Uniques from insert map should be in the originally provided map")
                .1 = Some(artist_id);
        }

        // make sure all artists have parent artist set (not even filtering by new ones, if there are
        // missing ones just fix them here)
        Artist::update_many()
            .col_expr(ArtistColumn::ParentArtistId, Expr::col(ArtistColumn::Id))
            .filter(ArtistColumn::ParentArtistId.is_null())
            .exec(&txn).await?;

        txn.commit().await?;

        mark_db_write();
        if amount_inserts > &0 {
            debug!("Inserted {:?} artists", amount_inserts);
        }
        Ok(map_to_unique.into_iter().map(|(write, unique)| {
            (write, unique_map[&unique].1.expect("At this point no entities should be unresolved"))
        }).collect())
    }


    #[allow(clippy::collapsible_else_if)]
    #[rustfmt::skip]
    async fn get_or_create_albums(&self, input: Vec<AlbumWrite>, permit: &ScrobblePermit) -> Result<HashMap<AlbumWrite, u32>, MalojaError> {

        let artist_writes: Vec<ArtistWrite> = input.iter().flat_map(|x| x.album_artists.clone().unwrap_or_else(Vec::new)).map(|x| x.into_artist_write()).collect();
        let artist_map = self.get_or_create_artists(artist_writes, permit).await?;

        let map_to_unique: HashMap<AlbumWrite, UniqueAlbum> = input.into_iter()
            .map(|write| {
                let unique = write.unique(&artist_map)?;
                Ok((write, unique))
            }).collect::<Result<HashMap<_, _>, MalojaError>>()?;

        // album, artists
        type AlbumInfo = (AlbumWrite, HashMap<u32, ArtistWriteContext>);
        let mut unique_map: HashMap<UniqueAlbum, (AlbumInfo, Option<u32>)> = map_to_unique
            .iter().map(|(write, unique)| (
                unique.clone(),
                (
                    (
                        write.clone(),
                        write.album_artists.clone().unwrap_or_else(Vec::new).iter().map(|x| {
                            (artist_map[&x.clone().into_artist_write()], x.clone())
                        }).collect::<HashMap<u32, ArtistWriteContext>>()
                    ),
                    None
                )
            )).collect();

        // fill in existing ones
        let unique_set: HashSet<UniqueAlbum> = unique_map.keys().cloned().collect();
        let unique_result_map = self.get_existing_album_ids(unique_set).await?;
        unique_result_map.into_iter().for_each(|(u, r)| {
            if let Some(id) = r {
                unique_map.get_mut(&u).expect("Uniques from result should be in the originally provided map").1 = Some(id);
            }
        });

        // create inserts for all remaining ones
        let inserts: HashMap<UniqueAlbum, (AlbumActiveModel, Vec<AlbumArtistActiveModel>)> = unique_map
            .iter()
            .filter(|(_, (_, result))| result.is_none())
            .map(|(unique, ((album, artists), result))| {
                let mut model = album_write_to_model(album.clone());
                let album_artist_inserts = artists.into_iter().map(|(id, context)| {
                        AlbumArtistActiveModel {
                            album_id: NotSet,
                            artist_id: Set(*id),
                            primary: Set(context.primary),
                            artist_alias: Set(context.alias.clone()),
                        }
                    }).collect();
                (unique.clone(), (model, album_artist_inserts))
            }).collect();

        // not as pretty as batch inserts, but to keep track of which model got which ID (sqlite doesnt guarantee order),
        // we do it all individually
        // using a txn should make the performance cost acceptable with sqlite, and we rarely insert lots of stuff
        // expect for the initial import
        let txn = self.connection.begin().await?;
        let amount_inserts = &inserts.len();
        for (unique, (insert, mut album_artists)) in inserts {
            let db_result = Album::insert(insert).exec(&txn).await?;
            let album_id: u32 = db_result.last_insert_id;
            unique_map.get_mut(&unique)
                .expect("Uniques from insert map should be in the originally provided map")
                .1 = Some(album_id);

            for aux_insert in &mut album_artists {
                aux_insert.album_id = Set(album_id);
            }

            AlbumArtist::insert_many(album_artists).exec(&txn).await?;
        }
        txn.commit().await?;

        mark_db_write();
        if amount_inserts > &0 {
            debug!("Inserted {:?} albums", amount_inserts);
        }
        Ok(map_to_unique.into_iter().map(|(write, unique)| {
            (write, unique_map[&unique].1.expect("At this point no entities should be unresolved"))
        }).collect())
    }

    #[allow(clippy::collapsible_else_if)]
    #[rustfmt::skip]
    async fn get_or_create_tracks(&self, input: Vec<TrackWrite>, permit: &ScrobblePermit) -> Result<HashMap<TrackWrite, u32>, MalojaError> {

        let artist_writes: Vec<ArtistWrite> = input.iter().flat_map(|x| x.artists.clone().unwrap_or_else(Vec::new)).map(|x| x.into_artist_write()).collect();
        let album_writes: Vec<AlbumWrite> = input.iter().filter_map(|x| x.album.clone()).collect();
        let artist_map = self.get_or_create_artists(artist_writes, &permit).await?;
        let album_map = self.get_or_create_albums(album_writes, &permit).await?;

        let map_to_unique: HashMap<TrackWrite, UniqueTrack> = input.into_iter()
            .map(|write| {
                let unique =  write.unique(&artist_map)?;
                Ok((write, unique))
            }).collect::<Result<HashMap<_, _>, MalojaError>>()?;

        // track, artists, album
        type TrackInfo = (TrackWrite, HashMap<u32, ArtistWriteContext>, Option<u32>);
        let mut unique_map: HashMap<UniqueTrack, (TrackInfo, Option<u32>)> = map_to_unique
            .iter().map(|(write, unique)| (
                // we will go through duplicates twice here and one write will be used as representative
                // for metadata that does not break identity (alias etc)
                unique.clone(),
                (
                    (
                        write.clone(),
                        write.artists.clone().unwrap_or_else(Vec::new).iter().map(|x| {
                            (artist_map[&x.clone().into_artist_write()], x.clone())
                        }).collect::<HashMap<u32, ArtistWriteContext>>(),
                        write.album.clone().and_then(|x| Some(album_map[&x].clone())),
                    ),
                    None
                )
            )).collect();

        // fill in existing ones
        let unique_set: HashSet<UniqueTrack> = unique_map.keys().cloned().collect();
        let unique_result_map = self.get_existing_track_ids(unique_set).await?;
        unique_result_map.into_iter().for_each(|(u, r)| {
            if let Some(id) = r {
                // TODO this fails if the track name exists for a different artist?
                unique_map.get_mut(&u).expect("Uniques from result should be in the originally provided map").1 = Some(id);
            }
        } );

        // create inserts for all remaining ones
        let inserts: HashMap<UniqueTrack, (TrackActiveModel, Vec<TrackArtistActiveModel>)> = unique_map
            .iter()
            .filter(|(_, (_, result))| result.is_none())
            .map(|(unique, ((track, artists, album), result))| {
                let mut model = track_write_to_model(track.clone());
                model.album_id = album.map(|x| Set(Some(x))).unwrap_or(NotSet);
                let track_artist_inserts = artists.into_iter().map(|(id, context)| {
                    TrackArtistActiveModel {
                        track_id: NotSet,
                        artist_id: Set(*id),
                        primary: Set(context.primary),
                        artist_alias: Set(context.alias.clone()),
                    }
                }).collect();
                (unique.clone(), (model, track_artist_inserts))
            }).collect();

        // not as pretty as batch inserts, but to keep track of which model got which ID (sqlite doesnt guarantee order),
        // we do it all individually
        // using a txn should make the performance cost acceptable with sqlite, and we rarely insert lots of stuff
        // expect for the initial import
        let txn = self.connection.begin().await?;
        let amount_inserts = &inserts.len();
        for (unique, (insert, mut track_artists)) in inserts {
            let db_result = Track::insert(insert).exec(&txn).await?;
            let track_id: u32 = db_result.last_insert_id;
            unique_map.get_mut(&unique)
                .expect("Uniques from insert map should be in the originally provided map")
                .1 = Some(track_id);

            for aux_insert in &mut track_artists {
                aux_insert.track_id = Set(track_id);
            }

            TrackArtist::insert_many(track_artists).exec(&txn).await?;
        }
        txn.commit().await?;

        mark_db_write();
        if amount_inserts > &0 {
            debug!("Inserted {:?} tracks", amount_inserts);
        }
        Ok(map_to_unique.into_iter().map(|(write, unique)| {
            (write, unique_map[&unique].1.expect("At this point no entities should be unresolved"))
        }).collect())
    }

    #[allow(clippy::collapsible_else_if)]
    #[rustfmt::skip]
    // this only takes ScrobblePermit even tho it writes attributed scrobbles
    // but its private so we're okay with that, cant think of a better way without reworking it all
    async fn create_scrobbles(&self, input: Vec<AttributedScrobbleWrite>, _fail_on_existing: bool, apply_rules: bool, permit: &ScrobblePermit) -> Result<HashMap<AttributedScrobbleWrite, i64>, MalojaError> {
        // this one is a bit different that the other entity ones because we never supply a scrobblewrite
        // as part of another entity to either create or fetch - scrobbles are only ever created (or patched?)

        let mut scrobble_track_write_map: HashMap<AttributedScrobbleWrite, TrackWrite> = input.clone().into_iter().map(|x| (x.clone(), x.write.track)).collect();
        // slightly inelegant place to do this but pragmatic
        if apply_rules {
            scrobble_track_write_map = scrobble_track_write_map.into_iter().map(|(scrobble, track)| (scrobble, apply_track_rules(track)) ).collect();
        }
        let track_writes: Vec<TrackWrite> = scrobble_track_write_map.iter().map(|(_, v)| v.clone()).collect();
        let track_id_map: HashMap<TrackWrite, u32> = self.get_or_create_tracks(track_writes, permit).await?;
        let scrobble_track_id_map: HashMap<AttributedScrobbleWrite, u32> = scrobble_track_write_map
            .into_iter().map(|(s,t)| (s, track_id_map[&t]) ).collect();

        let inserts: HashMap<AttributedScrobbleWrite, ScrobbleActiveModel> = scrobble_track_id_map
            .into_iter()
            .map(|(w,tid)| {
                let mut model = scrobble_write_to_model(w.write.clone());
                model.track_id = Set(tid);
                model.origin_client_id = Set(w.client_id);
                (w, model)
            }).collect();

        let mut result: HashMap<AttributedScrobbleWrite, i64> = HashMap::new();

        // ok so for scrobbles, where the ID is set before, we can do batch inserts and match by id
        let txn = self.connection.begin().await?;
        let amount_inserts = &inserts.len();
        for chunk in inserts.iter().collect::<Vec<_>>().chunks(BATCH_SIZE) {
            let chunk_inserts = chunk.to_vec();
            let actual_inserts: Vec<ScrobbleActiveModel> = chunk_inserts.into_iter().map(|(w,am)| am.to_owned()).collect();
            let db_result: Vec<i64> = Scrobble::insert_many(actual_inserts).exec_with_returning_keys(&txn).await?;
            for id in db_result {
                // we basically just get the key to match by input ts even tho we already have that
                // this in the model and could just build a result map based on that
                // this is just for pattern accuracy so we actually confirm each id has a db entry
                let key: AttributedScrobbleWrite = inserts.iter()
                    .find(|(w,am)| am.timestamp.clone() == Set(id) ).unwrap().0.clone();
                result.insert(key, id);
            }
        }
        txn.commit().await?;

        mark_db_write();
        if amount_inserts > &0 {
            debug!("Inserted {:?} scrobbles", amount_inserts);
        }
        Ok(result)
    }

    pub async fn submit_scrobbles(
        &self,
        input: Vec<ScrobbleWrite>,
        fail_on_existing: bool,
        apply_rules: bool,
        permit: &ScrobblePermit,
    ) -> Result<HashMap<AttributedScrobbleWrite, i64>, MalojaError> {
        let client = permit.get_client();
        let client_id = client.map(|c| c.id);
        let attributed = input
            .into_iter()
            .map(|w| AttributedScrobbleWrite { write: w, client_id: client_id })
            .collect();
        self.create_scrobbles(attributed, fail_on_existing, apply_rules, permit).await
    }

    pub async fn submit_attributed_scrobbles(
        &self,
        input: Vec<AttributedScrobbleWrite>,
        fail_on_existing: bool,
        apply_rules: bool,
        permit: &AttributedScrobblePermit,
    ) -> Result<HashMap<AttributedScrobbleWrite, i64>, MalojaError> {
        self.create_scrobbles(input, fail_on_existing, apply_rules, &permit.into()).await
    }

    pub async fn get_scrobbles_reads_from_creation_map(
        &self,
        input: HashMap<AttributedScrobbleWrite, i64>,
    ) -> Result<Vec<ScrobbleRead>, MalojaError> {
        let reads_map: HashMap<i64, ScrobbleRead> =
            self.resolve_scrobble_ids(input.values().cloned().collect()).await?;
        let mut reads = vec![];
        for input_write in input.keys() {
            let ts = input.get(&input_write).expect("Map should have all inputs");
            let read = reads_map.get(&ts).expect("Reads map should have all IDs");
            reads.push(read.to_owned());
        }
        Ok(reads)
    }
}

// includes client_id directly
// this should only be used by internals that skip permit check
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct AttributedScrobbleWrite {
    pub write: ScrobbleWrite,
    pub client_id: Option<u32>,
}
