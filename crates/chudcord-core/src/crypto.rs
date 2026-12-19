use chacha20poly1305::{
    aead::{Aead, KeyInit},
    XChaCha20Poly1305, XNonce,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret as X25519StaticSecret};

use crate::{CoreError, CoreResult};

/// Epoch-versioned symmetric Space encryption key (XChaCha20-Poly1305).
/// Rotated by Owner/Admin when kicking a member to prevent them reading future messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceKey {
    pub epoch: u32,
    pub key_bytes: [u8; 32],
}

impl SpaceKey {
    pub fn generate(epoch: u32) -> Self {
        let mut key_bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut key_bytes);
        Self { epoch, key_bytes }
    }

    pub fn encrypt(&self, plaintext: &[u8]) -> CoreResult<EncryptedEnvelope> {
        let mut nonce = [0u8; 24];
        rand::rngs::OsRng.fill_bytes(&mut nonce);
        let cipher = XChaCha20Poly1305::new(&self.key_bytes.into());
        let ciphertext = cipher
            .encrypt(XNonce::from_slice(&nonce), plaintext)
            .map_err(|e| CoreError::Crypto(format!("encrypt failed: {e}")))?;
        Ok(EncryptedEnvelope {
            epoch: self.epoch,
            nonce,
            ciphertext,
        })
    }

    pub fn decrypt(&self, envelope: &EncryptedEnvelope) -> CoreResult<Vec<u8>> {
        if envelope.epoch != self.epoch {
            return Err(CoreError::Crypto(format!(
                "key epoch mismatch: have {}, got {}",
                self.epoch, envelope.epoch
            )));
        }
        let cipher = XChaCha20Poly1305::new(&self.key_bytes.into());
        cipher
            .decrypt(XNonce::from_slice(&envelope.nonce), envelope.ciphertext.as_ref())
            .map_err(|_| CoreError::Crypto("space envelope decryption failed".into()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedEnvelope {
    pub epoch: u32,
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
}

/// Derive a deterministic 32-byte symmetric key for 1:1 DMs using X25519 ECDH + BLAKE3 KDF.
pub fn derive_dm_key(my_x25519_secret: &[u8; 32], peer_x25519_public: &[u8; 32]) -> SpaceKey {
    let secret = X25519StaticSecret::from(*my_x25519_secret);
    let peer_pk = X25519PublicKey::from(*peer_x25519_public);
    let shared = secret.diffie_hellman(&peer_pk);
    let derived = blake3::derive_key("chudcord-dm-key-v1", shared.as_bytes());
    SpaceKey {
        epoch: 1,
        key_bytes: derived,
    }
}

/// Seal a rotated SpaceKey for a specific member's X25519 public key.
pub fn seal_space_key_for_member(
    sender_x25519_secret: &[u8; 32],
    recipient_x25519_public: &[u8; 32],
    next_key: &SpaceKey,
) -> CoreResult<EncryptedEnvelope> {
    let pair_key = derive_dm_key(sender_x25519_secret, recipient_x25519_public);
    let bytes =
        serde_json::to_vec(next_key).map_err(|e| CoreError::Serialization(e.to_string()))?;
    pair_key.encrypt(&bytes)
}

/// Open a sealed SpaceKey from a sender's X25519 public key.
pub fn open_sealed_space_key(
    recipient_x25519_secret: &[u8; 32],
    sender_x25519_public: &[u8; 32],
    envelope: &EncryptedEnvelope,
) -> CoreResult<SpaceKey> {
    let pair_key = derive_dm_key(recipient_x25519_secret, sender_x25519_public);
    let bytes = pair_key.decrypt(envelope)?;
    serde_json::from_slice(&bytes).map_err(|e| CoreError::Serialization(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::LocalIdentity;

    #[test]
    fn space_key_encrypt_decrypt() {
        let key = SpaceKey::generate(1);
        let env = key.encrypt(b"hello chudcord").expect("encrypt");
        let plain = key.decrypt(&env).expect("decrypt");
        assert_eq!(plain, b"hello chudcord");
    }

    #[test]
    fn dm_key_and_key_rotation_roundtrip() {
        let alice = LocalIdentity::generate("AlicePC");
        let bob = LocalIdentity::generate("BobPC");

        let k_ab = derive_dm_key(&alice.x25519_secret, &bob.x25519_public());
        let k_ba = derive_dm_key(&bob.x25519_secret, &alice.x25519_public());
        assert_eq!(k_ab.key_bytes, k_ba.key_bytes);

        let rotated = SpaceKey::generate(2);
        let sealed =
            seal_space_key_for_member(&alice.x25519_secret, &bob.x25519_public(), &rotated)
                .expect("seal");
        let opened =
            open_sealed_space_key(&bob.x25519_secret, &alice.x25519_public(), &sealed)
                .expect("open");
        assert_eq!(opened, rotated);
    }
}
