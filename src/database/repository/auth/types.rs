use base64::Engine;
use base64::engine::general_purpose;
use sha2::{Digest, Sha256};
use crate::database::errors::MalojaError;

pub struct MalojaToken {
    token: String,
}

impl MalojaToken {

    pub fn show(self) -> String {
        self.token
        // consumes itself
    }

    pub fn from_str(token: &str) -> Result<MalojaToken, MalojaError> {
        if token.len() < 32 || !token.starts_with("mlj_") {
            Err(MalojaError::ParseError { message: "Not a valid token".to_string() })
        }
        else {
            Ok(MalojaToken { token: token.to_string() })
        }
    }

    pub fn generate_new() -> Self {
        let mut buf = [0u8; 48];
        rand::fill(&mut buf);
        let token = format!("mlj_{}", general_purpose::URL_SAFE_NO_PAD.encode(buf));
        Self { token }
    }

    pub fn hash(&self) -> String {
        let hash = Sha256::digest(self.token.as_bytes());
        let hash_hex = hash
            .iter().map(|b| format!("{:02x}", b))
            .collect();
        hash_hex
    }

    pub fn censored(&self) -> String {
        format!("{}...{}", &self.token[..4], &self.token[self.token.len()-4..])
    }

}