// music
pub mod album;
pub mod album_artist;
pub mod artist;
pub mod scrobble;
pub mod track;
pub mod track_artist;
// other
mod auth;
mod media;
mod meta;
mod thirdparty;

#[allow(unused_imports)]
pub use album::{
    ActiveModel as AlbumActiveModel, AlbumRead, AlbumWrite, Column as AlbumColumn, Entity as Album,
    Model as AlbumModel,
};
#[allow(unused_imports)]
pub use album_artist::{
    ActiveModel as AlbumArtistActiveModel, Entity as AlbumArtist, Model as AlbumArtistModel,
};
#[allow(unused_imports)]
pub use artist::{
    ActiveModel as ArtistActiveModel, ArtistRead, ArtistReadContext, ArtistWrite,
    ArtistWriteContext, Column as ArtistColumn, Entity as Artist, Model as ArtistModel,
};
#[allow(unused_imports)]
pub use scrobble::{
    ActiveModel as ScrobbleActiveModel, Column as ScrobbleColumn, Entity as Scrobble,
    Model as ScrobbleModel, ScrobbleRead, ScrobbleWrite,
};
use strum::Display;
#[allow(unused_imports)]
pub use track::{
    ActiveModel as TrackActiveModel, Column as TrackColumn, Entity as Track, Model as TrackModel,
    TrackRead, TrackWrite,
};
#[allow(unused_imports)]
pub use track_artist::{
    ActiveModel as TrackArtistActiveModel, Entity as TrackArtist, Model as TrackArtistModel,
};

#[allow(unused_imports)]
pub use auth::{
    ClientType, Singleton, StoredPasswordHash,
    client::{
        ActiveModel as ClientActiveModel, Column as ClientColumn, Entity as Client,
        Model as ClientModel,
    },
    login::{
        ActiveModel as LoginActiveModel, Column as LoginColumn, Entity as Login,
        Model as LoginModel,
    },
};

#[allow(unused_imports)]
pub use media::{
    FileIdentifier,
    artwork::{
        ActiveModel as ArtworkActiveModel, Column as ArtworkColumn, Entity as Artwork,
        Model as ArtworkModel,
    },
};

#[allow(unused_imports)]
pub use meta::{
    MetaKey,
    version::{
        ActiveModel as VersionActiveModel, Column as VersionColumn, Entity as Version,
        Model as VersionModel,
    },
};

#[allow(unused_imports)]
pub use thirdparty::{
    ThirdPartyApiKind,
    server::{
        ActiveModel as ThirdPartyActiveModel, Column as ThirdPartyColumn, Entity as ThirdParty,
        Model as ThirdPartyModel, default_thirdparties,
    },
};

use album_artist::Relation as AlbumArtistRelation;
use track_artist::Relation as TrackArtistRelation;

pub trait EntityWithArtwork {
    const ARTWORK_COLUMN: ArtworkColumn;
    const INFO_URL: &str;
    const PLACEHOLDER_PATH: &str;
    const VARIANT: EntityWithArtworkVariant;
}

#[derive(Hash, Clone, Eq, PartialEq, Copy, Display)]
pub enum EntityWithArtworkVariant {
    Artist,
    Track,
    Album,
}
