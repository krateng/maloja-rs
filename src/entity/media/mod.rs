use rand::prelude::IndexedRandom;
use sea_orm::DeriveValueType;
use serde::Serialize;
use crate::database::errors::MalojaError;

pub mod artwork;

const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";

#[derive(Clone, Debug, PartialEq, Eq, Hash, DeriveValueType, Serialize)]
pub struct FileIdentifier(String);

impl FileIdentifier {

    pub fn new() -> Self {
        let mut rng = rand::rng();
        let s: String = (0..32)
            .map(|_| *ALPHABET.choose(&mut rng).expect("Alphabet is constant my dude") as char)
            .collect();
        Self(s)
    }

    pub fn to_filename(&self) -> String {
        format!("{}.avif", self.0)
    }
}