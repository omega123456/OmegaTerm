use std::string::FromUtf8Error;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign_verify::{PublicKey, Signature};
use thiserror::Error;

const ACCEPTS_OUTDATED_SIGNATURES: bool = false;
const SIGNED_NAME_LABEL: &str = "file:";

#[derive(Debug, Error)]
pub enum SignatureError {
    #[error("the text is not base64: {0}")]
    NotBase64(#[from] base64::DecodeError),
    #[error("the decoded text is not readable: {0}")]
    NotText(#[from] FromUtf8Error),
    #[error("{0}")]
    Refused(#[from] minisign_verify::Error),
}

#[derive(Clone, Debug)]
pub struct SigningKey {
    key: PublicKey,
}

impl SigningKey {
    pub fn from_packager_text(text: &str) -> Result<Self, SignatureError> {
        Ok(Self {
            key: PublicKey::decode(&decoded(text)?)?,
        })
    }

    pub fn check(&self, signed: &SignedFile) -> Result<SignedName, SignatureError> {
        let signature = Signature::decode(&decoded(&signed.signature)?)?;
        self.key
            .verify(&signed.contents, &signature, ACCEPTS_OUTDATED_SIGNATURES)?;
        Ok(SignedName::in_comment(signature.trusted_comment()))
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SignedName(pub String);

impl SignedName {
    fn in_comment(comment: &str) -> Self {
        comment
            .split_once(SIGNED_NAME_LABEL)
            .map(|(_, name)| Self(name.trim().to_owned()))
            .unwrap_or_default()
    }
}

fn decoded(text: &str) -> Result<String, SignatureError> {
    Ok(String::from_utf8(STANDARD.decode(text.trim())?)?)
}

#[derive(Clone, Debug, Default)]
pub struct SignedFile {
    pub contents: Vec<u8>,
    pub signature: String,
}
