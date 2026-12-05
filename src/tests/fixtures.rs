use crate::database::repository::auth::auth_check::Authorization;
use crate::entity::scrobble::ScrobbleWrite;
use crate::entity::track::TrackWrite;
use crate::entity::{AlbumWrite, ArtistWriteContext};
use crate::AppState;
use rand::RngExt;
use rand::prelude::IndexedRandom;

#[rustfmt::skip]
const ARTIST_PRENAMES_FEMALE: &[&str] = &[
    "Jennie", "Soyeon", "Lalisa", "Dahyun", "Mina", "Tzuyu", "Jihyo", "Yura", "Nancy", "Yuqi", "Seolhyun",
    "Frieren", "Zelda", "Aqua", "Chris", "Azula", "Rem",
    "Sansa", "Gilly", "Melisandre", "Doreah", "Nymeria",
    "Gwen", "Livia", "Evennia", "Nika", "Devona", "Kehanni", "Jamei",
];
#[rustfmt::skip]
const ARTIST_PRENAMES_MALE: &[&str] = &[
    "Denethor", "Ecthelion", "Finarfin", "Fingolfin",
    "Celeborn", "Celebrimbor", "Elrond", "Elrohir", "Elladan",
    "Timo", "Ricardo", "Marcus", "Fernando", "Marco", "Thomas", "Pável", "Alexander",
    "Matthieu", "Ludovic", "Christian", "Antônio", "Sami", "Mario", "Serdar"
];
#[rustfmt::skip]
const ARTIST_PARTICLES_SHARED: &[&str] = &[
    "de ", "del ", "d'", "von ", "van ",
    "Mc", "Mac", "Al-",
];
#[rustfmt::skip]
const ARTIST_PARTICLES_FEMALE: &[&str] = &[
    "Ferch ", "Nic ", "Bint ", "Bat-",
];
#[rustfmt::skip]
const ARTIST_PARTICLES_MALE: &[&str] = &[
    "Ap ", "Fitz", "Ibn ", "Ben-",
];
#[rustfmt::skip]
const ARTIST_SURNAMES: &[&str] = &[
    "Schupfnudel", "Rahmschnitzel", "Maultasche", "Knoepfli",
    "Gipfeli", "Laugenstange", "Reisauflauf", "Spiegelei",
];
#[rustfmt::skip]
const SONG_DETERMINERS: &[&str] = &[
    "A", "The", "This", "That", "Some", "My", "Your", "Our",
];
#[rustfmt::skip]
const SONG_NOUNS: &[&str] = &[
    "Game", "Clash", "Storm", "Feast", "Dance", "Dream",
];
#[rustfmt::skip]
const SONG_PREPOSITIONS: &[&str] = &[
    "of", "at", "on", "in", "by",
    "into", "onto", "from", "with",
];
#[rustfmt::skip]
const SONG_NOUNS_PLURAL: &[&str] = &[
    "Legends", "Shadows", "Echoes", "Whispers",
    "Fires", "Waves", "Hearts", "Tales", "Stars",
    "Dreams", "Spirits", "Secrets", "Storms",
];

pub async fn fixture(
    amount_artists: u32,
    amount_tracks: u32,
    amount_albums: u32,
    amount_scrobbles: u32,
    state: &AppState,
) {
    let mut rng = rand::rng();

    let mut artists = vec![];
    for _i in 0..amount_artists {
        let (artist_prenames, artist_particles) = match rng.random_bool(0.5) {
            true => (
                ARTIST_PRENAMES_FEMALE,
                [ARTIST_PARTICLES_FEMALE, ARTIST_PARTICLES_SHARED].concat(),
            ),
            false => {
                (ARTIST_PRENAMES_MALE, [ARTIST_PARTICLES_MALE, ARTIST_PARTICLES_SHARED].concat())
            }
        };
        artists.push(ArtistWriteContext {
            id: None,
            name: Some(format!(
                "{} {}{}",
                artist_prenames.choose(&mut rng).unwrap(),
                artist_particles.choose(&mut rng).unwrap(),
                ARTIST_SURNAMES.choose(&mut rng).unwrap()
            )),
            alias: None,
            primary: true,
            mbid: None,
            spotify_id: None,
        });
    }

    let mut albums = vec![];
    for _i in 0..amount_albums {
        let artist_amount =
            *[1usize, 1usize, 1usize, 2usize, 2usize, 3usize].choose(&mut rng).unwrap();
        let album_artists: Vec<&ArtistWriteContext> =
            artists.sample(&mut rng, artist_amount).collect();
        let album_artists = album_artists.into_iter().map(|x| x.to_owned()).collect();

        albums.push(AlbumWrite {
            id: None,
            album_title: Some(format!(
                "{} {} {} {}",
                SONG_DETERMINERS.choose(&mut rng).unwrap(),
                SONG_NOUNS.choose(&mut rng).unwrap(),
                SONG_PREPOSITIONS.choose(&mut rng).unwrap(),
                SONG_NOUNS_PLURAL.choose(&mut rng).unwrap()
            )),
            album_artists: Some(album_artists),
            mbid: None,
            spotify_id: None,
        });
    }

    let mut tracks = vec![];
    for _i in 0..amount_tracks {
        let artist_amount =
            *[1usize, 1usize, 1usize, 2usize, 2usize, 3usize].choose(&mut rng).unwrap();
        let track_artists: Vec<&ArtistWriteContext> =
            artists.sample(&mut rng, artist_amount).collect();
        let track_artists = track_artists.into_iter().map(|x| x.to_owned()).collect();
        // wtf is this code

        tracks.push(TrackWrite {
            id: None,
            title: Some(format!(
                "{} {} {} {}",
                SONG_DETERMINERS.choose(&mut rng).unwrap(),
                SONG_NOUNS.choose(&mut rng).unwrap(),
                SONG_PREPOSITIONS.choose(&mut rng).unwrap(),
                SONG_NOUNS_PLURAL.choose(&mut rng).unwrap()
            )),
            artists: Some(track_artists),
            track_length: None,
            album: albums.sample(&mut rng, 1).next().map(|x| x.to_owned()),
            mbid: None,
            spotify_id: None,
        });
    }

    let time = chrono::Utc::now() - chrono::Duration::days(1);
    let mut timestamp = time.timestamp();

    let mut scrobbles = vec![];
    for _i in 0..amount_scrobbles {
        scrobbles.push(ScrobbleWrite {
            timestamp: Some(timestamp),
            track: tracks.choose(&mut rng).unwrap().to_owned(),
            listen_duration: None,
        });

        timestamp += rng.random_range(200..2000);
    }

    let auth = Authorization::for_test();
    let permit = (&auth).try_into().unwrap();

    state.db.submit_scrobbles(scrobbles, false, false, &permit).await.unwrap();
}
