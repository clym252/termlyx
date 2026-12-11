//! Format v2 (`docs/crypto.md`, "Format v2"): the vault key wrap under the
//! account secret, the add-device code's key check and the safety code.
//!
//! Format v1 seals the vault key to the account public key, which anyone who
//! knows that public key (the sync server) can do, so a device joining from
//! server material cannot tell a key the server made from the account's own.
//! The v2 wrap can only be made with the account secret; a device that holds
//! a proven key adds it on unlock, and the sync engine uploads it once.

use core_crypto::{
    VAULT_CHECK_LEN, ct_equal, safety_code, unwrap_vault_key, vault_key_check, wrap_vault_key,
};
use secrecy::ExposeSecret;

use super::service::keys;
use super::{VaultError, VaultService};

impl VaultService {
    /// Adds the v2 wrap to an unlocked vault that has none, unless its key
    /// is unconfirmed. Does nothing when locked.
    pub(super) fn upgrade_vault_wrap(&self) -> Result<(), VaultError> {
        let Some(u) = self.unlocked.as_ref() else {
            return Ok(());
        };
        let store = &self.store;
        if store.account_get(keys::VAULT_KEY_BY_ACCOUNT)?.is_some()
            || store.account_get(keys::VAULT_KEY_UNCONFIRMED)?.is_some()
        {
            return Ok(());
        }
        let wrap = wrap_vault_key(
            u.account.secret.expose_secret(),
            u.vault_key.expose_secret(),
            &u.vault_id.to_string(),
            u.key_version,
        );
        store.account_put(keys::VAULT_KEY_BY_ACCOUNT, &wrap)?;
        Ok(())
    }

    /// This device's v2 wrap of the vault key, if it has one. Works locked.
    pub fn vault_key_wrap(&self) -> Result<Option<Vec<u8>>, VaultError> {
        self.load_account()?;
        Ok(self.store.account_get(keys::VAULT_KEY_BY_ACCOUNT)?)
    }

    /// Checks a v2 wrap from the sync server against the unlocked vault key
    /// and, when this device has no wrap yet, keeps it. A wrap that opens to
    /// this device's key proves the key (only the account secret makes one),
    /// so an unconfirmed mark is cleared. A wrap that does not open, or
    /// opens to another key, is [`VaultError::BadMaterial`]: the key this
    /// device holds is not the account's.
    pub fn adopt_vault_key_wrap(&mut self, wrap: &[u8]) -> Result<(), VaultError> {
        let u = self.unlocked.as_ref().ok_or(VaultError::Locked)?;
        let key = unwrap_vault_key(
            u.account.secret.expose_secret(),
            wrap,
            &u.vault_id.to_string(),
            u.key_version,
        )
        .map_err(|_| VaultError::BadMaterial("vault key wrap does not open"))?;
        if !ct_equal(key.expose_secret(), u.vault_key.expose_secret()) {
            return Err(VaultError::BadMaterial(
                "the account's vault key differs from this device's",
            ));
        }
        let store = &self.store;
        let keep = store.account_get(keys::VAULT_KEY_BY_ACCOUNT)?.is_none();
        store.atomically(|| -> Result<(), VaultError> {
            if keep {
                store.account_put(keys::VAULT_KEY_BY_ACCOUNT, wrap)?;
            }
            store.account_delete(keys::VAULT_KEY_UNCONFIRMED)?;
            Ok(())
        })
    }

    /// The vault key check a version 2 add-device code carries.
    /// [`VaultError::Locked`] when locked.
    pub fn vault_key_check(&self) -> Result<[u8; VAULT_CHECK_LEN], VaultError> {
        let u = self.unlocked.as_ref().ok_or(VaultError::Locked)?;
        Ok(vault_key_check(
            u.vault_key.expose_secret(),
            &u.vault_id.to_string(),
        ))
    }

    /// The safety code (`ABCD-EFGH-JKLM-NOPQ`) two devices of this vault
    /// show alike. [`VaultError::Locked`] when locked.
    pub fn safety_code(&self) -> Result<String, VaultError> {
        let u = self.unlocked.as_ref().ok_or(VaultError::Locked)?;
        Ok(safety_code(
            u.vault_key.expose_secret(),
            &u.vault_id.to_string(),
        ))
    }

    /// Whether this device joined its vault key without proof (no v2 wrap,
    /// no code check). The app then shows the safety code to compare with
    /// another device. Works locked.
    pub fn vault_key_unconfirmed(&self) -> Result<bool, VaultError> {
        Ok(self
            .store
            .account_get(keys::VAULT_KEY_UNCONFIRMED)?
            .is_some())
    }

    /// The person compared the safety code with another device and it
    /// matched: the key counts as proven and gets its v2 wrap.
    /// [`VaultError::Locked`] when locked.
    pub fn confirm_vault_key(&mut self) -> Result<(), VaultError> {
        if self.unlocked.is_none() {
            return Err(VaultError::Locked);
        }
        self.store.account_delete(keys::VAULT_KEY_UNCONFIRMED)?;
        self.upgrade_vault_wrap()
    }
}
