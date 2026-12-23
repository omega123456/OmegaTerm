use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign::KeyPair;
use omegaterm_engine::agents::rule_updates::SignedFile;

pub struct Signer {
    keys: KeyPair,
}

impl Signer {
    pub fn new() -> Self {
        Self {
            keys: KeyPair::generate_unencrypted_keypair().unwrap(),
        }
    }

    pub fn public_key(&self) -> String {
        STANDARD.encode(self.keys.pk.to_box().unwrap().into_string())
    }

    pub fn sign(&self, contents: &[u8], file_name: &str) -> SignedFile {
        let comment = format!("timestamp:1\tfile:{file_name}");
        let signature = minisign::sign(
            Some(&self.keys.pk),
            &self.keys.sk,
            contents,
            Some(&comment),
            None,
        );
        SignedFile {
            contents: contents.to_vec(),
            signature: STANDARD.encode(signature.unwrap().into_string()),
        }
    }
}
