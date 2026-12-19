use argon2::Argon2;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chacha20poly1305::{
    aead::{Aead, KeyInit},
    XChaCha20Poly1305, XNonce,
};
use chrono::Utc;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret as X25519StaticSecret};

use crate::{CoreError, CoreResult};

/// Permanent 32-byte Ed25519 public key identifying a user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct UserId(pub [u8; 32]);

impl UserId {
    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    pub fn short_id(&self) -> String {
        self.to_hex().chars().take(10).collect()
    }

    pub fn from_hex(s: &str) -> CoreResult<Self> {
        let bytes = hex::decode(s.trim()).map_err(|e| CoreError::InvalidFormat(e.to_string()))?;
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| CoreError::InvalidFormat("expected 32-byte UserId".into()))?;
        Ok(Self(arr))
    }

    pub fn verifying_key(&self) -> CoreResult<VerifyingKey> {
        VerifyingKey::from_bytes(&self.0)
            .map_err(|e| CoreError::InvalidFormat(format!("invalid Ed25519 key: {e}")))
    }
}

impl std::fmt::Display for UserId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// 32-byte Ed25519 public key identifying a specific device authorized by a root UserId.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DeviceId(pub [u8; 32]);

impl DeviceId {
    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    pub fn from_hex(s: &str) -> CoreResult<Self> {
        let bytes = hex::decode(s.trim()).map_err(|e| CoreError::InvalidFormat(e.to_string()))?;
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| CoreError::InvalidFormat("expected 32-byte DeviceId".into()))?;
        Ok(Self(arr))
    }

    pub fn verifying_key(&self) -> CoreResult<VerifyingKey> {
        VerifyingKey::from_bytes(&self.0)
            .map_err(|e| CoreError::InvalidFormat(format!("invalid device Ed25519 key: {e}")))
    }
}

/// Signed certificate binding a DeviceId + X25519 public key to a permanent Root UserId.
/// Enables future multi-device support without changing wire formats or database schemas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceCertificate {
    pub user_id: UserId,
    pub device_id: DeviceId,
    pub x25519_public: [u8; 32],
    pub device_name: String,
    pub issued_at_ms: i64,
    pub root_signature: Vec<u8>,
}

impl DeviceCertificate {
    fn canonical_bytes(
        user_id: &UserId,
        device_id: &DeviceId,
        x25519_public: &[u8; 32],
        device_name: &str,
        issued_at_ms: i64,
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(128);
        buf.extend_from_slice(b"chudcord-device-cert-v1");
        buf.extend_from_slice(&user_id.0);
        buf.extend_from_slice(&device_id.0);
        buf.extend_from_slice(x25519_public);
        buf.extend_from_slice(&(device_name.len() as u32).to_le_bytes());
        buf.extend_from_slice(device_name.as_bytes());
        buf.extend_from_slice(&issued_at_ms.to_le_bytes());
        buf
    }

    pub fn verify(&self) -> CoreResult<()> {
        let root_vk = self.user_id.verifying_key()?;
        let sig_bytes: [u8; 64] = self
            .root_signature
            .as_slice()
            .try_into()
            .map_err(|_| CoreError::InvalidSignature("certificate signature must be 64 bytes".into()))?;
        let sig = Signature::from_bytes(&sig_bytes);
        let msg = Self::canonical_bytes(
            &self.user_id,
            &self.device_id,
            &self.x25519_public,
            &self.device_name,
            self.issued_at_ms,
        );
        root_vk
            .verify(&msg, &sig)
            .map_err(|e| CoreError::InvalidSignature(format!("device cert verify failed: {e}")))
    }
}

/// Complete local identity state stored securely on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalIdentity {
    pub root_secret: [u8; 32],
    pub device_secret: [u8; 32],
    pub x25519_secret: [u8; 32],
    pub certificate: DeviceCertificate,
}

impl LocalIdentity {
    pub fn generate(device_name: impl Into<String>) -> Self {
        let mut rng = rand::rngs::OsRng;
        let mut root_secret = [0u8; 32];
        rng.fill_bytes(&mut root_secret);
        Self::from_root_secret(root_secret, device_name)
    }

    pub fn from_root_secret(root_secret: [u8; 32], device_name: impl Into<String>) -> Self {
        let mut rng = rand::rngs::OsRng;
        let mut device_secret = [0u8; 32];
        let mut x25519_secret = [0u8; 32];
        rng.fill_bytes(&mut device_secret);
        rng.fill_bytes(&mut x25519_secret);

        let root_sk = SigningKey::from_bytes(&root_secret);
        let device_sk = SigningKey::from_bytes(&device_secret);
        let x25519_sk = X25519StaticSecret::from(x25519_secret);
        let x25519_pk = X25519PublicKey::from(&x25519_sk);

        let user_id = UserId(root_sk.verifying_key().to_bytes());
        let device_id = DeviceId(device_sk.verifying_key().to_bytes());
        let device_name = device_name.into();
        let issued_at_ms = Utc::now().timestamp_millis();

        let msg = DeviceCertificate::canonical_bytes(
            &user_id,
            &device_id,
            x25519_pk.as_bytes(),
            &device_name,
            issued_at_ms,
        );
        let root_signature = root_sk.sign(&msg).to_bytes().to_vec();

        let certificate = DeviceCertificate {
            user_id,
            device_id,
            x25519_public: *x25519_pk.as_bytes(),
            device_name,
            issued_at_ms,
            root_signature,
        };

        Self {
            root_secret,
            device_secret,
            x25519_secret,
            certificate,
        }
    }

    pub fn user_id(&self) -> UserId {
        self.certificate.user_id
    }

    pub fn device_id(&self) -> DeviceId {
        self.certificate.device_id
    }

    pub fn x25519_public(&self) -> [u8; 32] {
        self.certificate.x25519_public
    }

    pub fn sign_with_device(&self, message: &[u8]) -> Vec<u8> {
        let sk = SigningKey::from_bytes(&self.device_secret);
        sk.sign(message).to_bytes().to_vec()
    }

    /// Format the 32-byte root secret + 2-byte BLAKE3 checksum as a clean grouped recovery key.
    pub fn recovery_phrase(&self) -> String {
        let checksum = blake3::hash(&self.root_secret);
        let mut payload = Vec::with_capacity(34);
        payload.extend_from_slice(&self.root_secret);
        payload.extend_from_slice(&checksum.as_bytes()[..2]);
        let encoded = hex::encode_upper(payload);
        // Group into 4-character blocks separated by dashes for easy transcription.
        encoded
            .as_bytes()
            .chunks(4)
            .map(|c| std::str::from_utf8(c).unwrap_or_default())
            .collect::<Vec<_>>()
            .join("-")
    }

    /// Restore a root identity from a recovery phrase generated by `recovery_phrase()`.
    pub fn from_recovery_phrase(phrase: &str, device_name: impl Into<String>) -> CoreResult<Self> {
        let cleaned: String = phrase
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .collect();
        let bytes = hex::decode(cleaned)
            .map_err(|e| CoreError::InvalidFormat(format!("invalid recovery phrase: {e}")))?;
        if bytes.len() != 34 {
            return Err(CoreError::InvalidFormat(
                "recovery phrase must decode to 34 bytes".into(),
            ));
        }
        let mut root_secret = [0u8; 32];
        root_secret.copy_from_slice(&bytes[..32]);
        let expected = blake3::hash(&root_secret);
        if expected.as_bytes()[..2] != bytes[32..34] {
            return Err(CoreError::InvalidFormat(
                "recovery phrase checksum mismatch — check for typos".into(),
            ));
        }
        Ok(Self::from_root_secret(root_secret, device_name))
    }

    /// Export password-encrypted backup string (`chudcord-backup-v1:...`).
    pub fn export_encrypted_backup(&self, passphrase: &str) -> CoreResult<String> {
        if passphrase.len() < 4 {
            return Err(CoreError::Crypto(
                "passphrase must be at least 4 characters".into(),
            ));
        }
        let mut rng = rand::rngs::OsRng;
        let mut salt = [0u8; 16];
        let mut nonce_bytes = [0u8; 24];
        rng.fill_bytes(&mut salt);
        rng.fill_bytes(&mut nonce_bytes);

        let mut key = [0u8; 32];
        Argon2::default()
            .hash_password_into(passphrase.as_bytes(), &salt, &mut key)
            .map_err(|e| CoreError::Crypto(format!("argon2 failed: {e}")))?;

        let plaintext = serde_json::to_vec(self)
            .map_err(|e| CoreError::Serialization(e.to_string()))?;
        let cipher = XChaCha20Poly1305::new(&key.into());
        let ciphertext = cipher
            .encrypt(XNonce::from_slice(&nonce_bytes), plaintext.as_ref())
            .map_err(|e| CoreError::Crypto(format!("backup encrypt failed: {e}")))?;

        let mut blob = Vec::with_capacity(16 + 24 + ciphertext.len());
        blob.extend_from_slice(&salt);
        blob.extend_from_slice(&nonce_bytes);
        blob.extend_from_slice(&ciphertext);

        Ok(format!(
            "chudcord-backup-v1:{}",
            URL_SAFE_NO_PAD.encode(blob)
        ))
    }

    /// Import identity from an encrypted backup string.
    pub fn import_encrypted_backup(backup: &str, passphrase: &str) -> CoreResult<Self> {
        let encoded = backup
            .trim()
            .strip_prefix("chudcord-backup-v1:")
            .ok_or_else(|| CoreError::InvalidFormat("missing chudcord-backup-v1 prefix".into()))?;
        let blob = URL_SAFE_NO_PAD
            .decode(encoded)
            .map_err(|e| CoreError::InvalidFormat(format!("invalid base64: {e}")))?;
        if blob.len() < 41 {
            return Err(CoreError::InvalidFormat("backup payload truncated".into()));
        }
        let salt = &blob[..16];
        let nonce_bytes = &blob[16..40];
        let ciphertext = &blob[40..];

        let mut key = [0u8; 32];
        Argon2::default()
            .hash_password_into(passphrase.as_bytes(), salt, &mut key)
            .map_err(|e| CoreError::Crypto(format!("argon2 failed: {e}")))?;

        let cipher = XChaCha20Poly1305::new(&key.into());
        let plaintext = cipher
            .decrypt(XNonce::from_slice(nonce_bytes), ciphertext)
            .map_err(|_| CoreError::Crypto("wrong passphrase or corrupted backup".into()))?;

        let identity: Self = serde_json::from_slice(&plaintext)
            .map_err(|e| CoreError::Serialization(e.to_string()))?;
        identity.certificate.verify()?;
        Ok(identity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_certificate_and_recovery_roundtrip() {
        let id = LocalIdentity::generate("TestPC");
        id.certificate.verify().expect("cert should verify");

        let phrase = id.recovery_phrase();
        let restored =
            LocalIdentity::from_recovery_phrase(&phrase, "NewPC").expect("restore should work");
        assert_eq!(id.user_id(), restored.user_id());
        assert_ne!(id.device_id(), restored.device_id());
        restored.certificate.verify().expect("new cert verifies");
    }

    #[test]
    fn encrypted_backup_roundtrip() {
        let id = LocalIdentity::generate("Workstation");
        let backup = id
            .export_encrypted_backup("super-secret-pass")
            .expect("export");
        let restored = LocalIdentity::import_encrypted_backup(&backup, "super-secret-pass")
            .expect("import");
        assert_eq!(id.user_id(), restored.user_id());
        assert_eq!(id.device_id(), restored.device_id());

        assert!(LocalIdentity::import_encrypted_backup(&backup, "wrong-pass").is_err());
    }
}
