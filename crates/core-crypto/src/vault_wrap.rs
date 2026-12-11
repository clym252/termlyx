//! Format v2: the vault key wrapped under a key only the account owner can
//! derive, and the short checks a joining device uses to confirm it.
//!
//! The v1 sealed vault key ([`crate::hpke_wrap`]) is HPKE base mode: anyone who
//! knows the account's public key, the sync server included, can seal a key of
//! their own choosing to it. The v2 wrap is an ordinary envelope under
//! `VaultWrapKey = HKDF-SHA256(IKM = account secret, info =
//! "tether/vault-wrap/v2")`, so making one needs the account secret, which the
//! server never holds (it only stores it wrapped by the password and the
//! recovery key). See `docs/crypto.md`, "Format v2".

use data_encoding::BASE32_NOPAD;
use hkdf::Hkdf;
use secrecy::SecretBox;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::envelope::{Aad, open, seal};
use crate::error::CryptoError;

const INFO_VAULT_WRAP: &[u8] = b"tether/vault-wrap/v2";
const INFO_VAULT_CHECK: &str = "tether/vault-check/v2|";
const INFO_SAFETY_CODE: &str = "tether/safety-code/v2|";

/// Size of a v2 vault key wrap: an envelope over 32 bytes.
pub const VAULT_WRAP_LEN: usize = 41 + 32;
/// Size of the vault key check carried in a v2 add-device code.
pub const VAULT_CHECK_LEN: usize = 16;

fn vault_wrap_key(account_secret: &[u8; 32]) -> Zeroizing<[u8; 32]> {
    let hk = Hkdf::<Sha256>::new(None, account_secret);
    let mut out = Zeroizing::new([0u8; 32]);
    hk.expand(INFO_VAULT_WRAP, out.as_mut_slice())
        .expect("32 bytes is a valid HKDF-SHA256 output length");
    out
}

fn wrap_aad(vault_id: &str, key_version: u32) -> Aad<'_> {
    Aad {
        id: "vault-key",
        vault_id,
        kind: "wrap",
        key_version,
    }
}

/// Wraps `vault_key` under the key derived from `account_secret`, bound to
/// `vault_id` and `key_version`. 73 bytes.
///
/// # Panics
///
/// If `vault_id` contains `|` (vault ids are UUIDs), or the OS RNG fails.
pub fn wrap_vault_key(
    account_secret: &[u8; 32],
    vault_key: &[u8; 32],
    vault_id: &str,
    key_version: u32,
) -> Vec<u8> {
    seal(
        &vault_wrap_key(account_secret),
        &wrap_aad(vault_id, key_version),
        vault_key,
    )
}

/// Reverses [`wrap_vault_key`].
///
/// # Errors
///
/// Envelope errors from [`open`] (any tampering, another account's secret,
/// another vault or key version is [`CryptoError::Decrypt`]), plus
/// [`CryptoError::Format`] if the plaintext is not 32 bytes.
pub fn unwrap_vault_key(
    account_secret: &[u8; 32],
    wrapped: &[u8],
    vault_id: &str,
    key_version: u32,
) -> Result<SecretBox<[u8; 32]>, CryptoError> {
    let pt = open(
        &vault_wrap_key(account_secret),
        &wrap_aad(vault_id, key_version),
        wrapped,
    )?;
    let bytes: [u8; 32] = pt.as_slice().try_into().map_err(|_| CryptoError::Format)?;
    Ok(SecretBox::new(Box::new(bytes)))
}

fn expand_vault_key<const N: usize>(vault_key: &[u8; 32], info: &str, vault_id: &str) -> [u8; N] {
    let hk = Hkdf::<Sha256>::new(None, vault_key);
    let mut out = [0u8; N];
    hk.expand(format!("{info}{vault_id}").as_bytes(), &mut out)
        .expect("short HKDF-SHA256 output length");
    out
}

/// A 128-bit check of the vault key, put in an add-device code by a device
/// that holds the key. One-way: it reveals nothing usable about the key.
pub fn vault_key_check(vault_key: &[u8; 32], vault_id: &str) -> [u8; VAULT_CHECK_LEN] {
    expand_vault_key(vault_key, INFO_VAULT_CHECK, vault_id)
}

/// The safety code two devices show so a person can compare them: 80 bits of
/// `HKDF(vault key)` as 16 base32 characters in four groups (`ABCD-EFGH-…`).
/// Long enough that a server cannot search for a key of its own that shows the
/// same code.
pub fn safety_code(vault_key: &[u8; 32], vault_id: &str) -> String {
    let bytes: [u8; 10] = expand_vault_key(vault_key, INFO_SAFETY_CODE, vault_id);
    let text = BASE32_NOPAD.encode(&bytes);
    text.as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).expect("base32 is ASCII"))
        .collect::<Vec<_>>()
        .join("-")
}

/// Whether two keys or checks are equal, in time that does not depend on
/// where they first differ.
pub fn ct_equal(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let diff = a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y));
    std::hint::black_box(diff) == 0
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::*;

    const VAULT: &str = "0198c0de-0000-7000-8000-000000000001";

    #[test]
    fn ct_equal_compares_whole_slices() {
        assert!(ct_equal(&[1, 2, 3], &[1, 2, 3]));
        assert!(!ct_equal(&[1, 2, 3], &[1, 2, 4]));
        assert!(!ct_equal(&[1, 2, 3], &[1, 2]));
    }

    #[test]
    fn wrap_round_trips_and_is_bound() {
        let secret = [1u8; 32];
        let key = [2u8; 32];
        let w = wrap_vault_key(&secret, &key, VAULT, 1);
        assert_eq!(w.len(), VAULT_WRAP_LEN);
        assert_eq!(
            unwrap_vault_key(&secret, &w, VAULT, 1)
                .unwrap()
                .expose_secret(),
            &key
        );
        assert_eq!(
            unwrap_vault_key(&[9u8; 32], &w, VAULT, 1).err(),
            Some(CryptoError::Decrypt)
        );
        assert_eq!(
            unwrap_vault_key(&secret, &w, "0198c0de-0000-7000-8000-000000000002", 1).err(),
            Some(CryptoError::Decrypt)
        );
        assert_eq!(
            unwrap_vault_key(&secret, &w, VAULT, 2).err(),
            Some(CryptoError::Decrypt)
        );
    }

    #[test]
    fn safety_code_shape_and_binding() {
        let code = safety_code(&[2u8; 32], VAULT);
        assert_eq!(code.len(), 19);
        assert_eq!(code.matches('-').count(), 3);
        assert_ne!(code, safety_code(&[3u8; 32], VAULT));
        assert_ne!(
            vault_key_check(&[2u8; 32], VAULT),
            vault_key_check(&[3u8; 32], VAULT)
        );
    }
}
