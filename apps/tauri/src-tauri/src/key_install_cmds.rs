//! Installing a stored key's public half on a vault host, as `ssh-copy-id`
//! does: `key_install_target` says which server and account would change,
//! the user confirms that, and `key_install` adds the key to that account's
//! `~/.ssh/authorized_keys` over the host's own connection. The private key
//! never leaves the app; it only signs the check at the end.

use std::sync::Arc;

use core_api::vault::VaultService;
use core_model::{Host, Id, Identity, SshKey};
use core_ssh::keys::{self, KeyError};
use core_ssh::{
    AuthMethod, HostKeyInfo, INSTALL_KEY_MAX_BYTES, InstallKeyReply, NoProgress, NoPrompter,
    SameHostKey, SshError, install_key_command, parse_install_key_reply,
};
use secrecy::ExposeSecret;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::state::{AppState, CmdError};

/// The server account a key would be installed on: what the user is shown,
/// and what `key_install` must still find when they confirm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeyInstallTargetDto {
    pub host_id: Id,
    pub address: String,
    pub port: u16,
    pub username: String,
    /// The host already signs in with this very key, so there is nothing to
    /// install (and no other way in to install it with).
    pub uses_key: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyInstallOutcome {
    Added,
    /// It was there already; the server was not changed.
    Present,
}

/// What a sign-in with only the installed key came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KeySignIn {
    Accepted,
    /// The server refused it, or wants something else as well.
    Refused,
    /// Not tried (the key's passphrase is not stored) or the connection failed.
    Untested,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyInstalledDto {
    pub outcome: KeyInstallOutcome,
    pub sign_in: KeySignIn,
}

fn stored_key(v: &VaultService, key_id: Id) -> Result<SshKey, CmdError> {
    v.get::<SshKey>(key_id)?
        .ok_or_else(|| CmdError::not_found(format!("ssh_key {key_id}")))
}

/// Why the script did not install the key, for the user.
fn refusal(reply: Option<InstallKeyReply>) -> Option<CmdError> {
    use InstallKeyReply::*;
    let message = match reply {
        Some(Added | Present) => return None,
        Some(NoHome) => {
            "That account has no home folder on the server, so there is nowhere to add the key."
        }
        Some(NoSshDir) => "Could not create the .ssh folder in that account's home folder.",
        Some(Unreadable) => {
            "The account's authorized_keys file cannot be read, so nothing was changed."
        }
        Some(Unwritable) => {
            "The account's authorized_keys file cannot be written. The disk may be full or the file read-only."
        }
        Some(NotStored) => "The server reported no error, but the key is not in authorized_keys.",
        None => {
            "The server did not run the install command. This works on Linux, macOS and other Unix-like servers. For a router, a switch or Windows, copy the public key and add it there by hand."
        }
    };
    Some(CmdError::new("keyInstall", message))
}

impl AppState {
    /// The server and account that installing `key_id` on `host_id` would
    /// change. Does not connect.
    pub async fn key_install_target(
        &self,
        key_id: Id,
        host_id: Id,
    ) -> Result<KeyInstallTargetDto, CmdError> {
        let params = self.connect_params(host_id, 80, 24).await?;
        self.with_vault(move |v| {
            stored_key(v, key_id)?;
            v.get::<Host>(host_id)?
                .ok_or_else(|| CmdError::not_found(format!("host {host_id}")))?;
            let uses_key = match v.effective_settings(host_id)?.identity_id.value {
                Some(id) => v.get::<Identity>(id)?.and_then(|i| i.key_id) == Some(key_id),
                None => false,
            };
            Ok(KeyInstallTargetDto {
                host_id,
                address: params.host,
                port: params.port,
                username: params.username,
                uses_key,
            })
        })
        .await
    }

    /// Adds the public half of `key_id` to the account the user confirmed
    /// (`target`, from [`key_install_target`](Self::key_install_target)),
    /// then tries a sign-in with the key. Refuses with `targetChanged` when
    /// the host now leads elsewhere: sync can change it at any time, and an
    /// open connection keeps the login it was made with.
    pub async fn key_install(
        &self,
        key_id: Id,
        target: KeyInstallTargetDto,
    ) -> Result<KeyInstalledDto, CmdError> {
        let host_id = target.host_id;
        if self.key_install_target(key_id, host_id).await? != target {
            return Err(CmdError::new(
                "targetChanged",
                "This host's address or login has just changed. Check it and try again.",
            ));
        }
        let key = self.with_vault(move |v| stored_key(v, key_id)).await?;
        let command = install_key_command(&key.public_openssh)?;

        let (guard, conn) = self.host_connection(host_id, Arc::new(NoProgress)).await?;
        // `conn` keeps the connection alive from here.
        drop(guard);
        let ran = if conn.is_login(&target.address, target.port, &target.username) {
            tracing::info!(host = %host_id, "installing a public key");
            conn.exec_capture(&command, INSTALL_KEY_MAX_BYTES)
                .await
                .map_err(CmdError::from)
        } else {
            Err(CmdError::new(
                "targetChanged",
                "This host is still connected with an older address or login. Close its terminals, files and forwards, then try again.",
            ))
        };
        let host_key = conn.host_key().cloned();
        drop(conn);
        self.release_if_idle(host_id).await;

        let reply = parse_install_key_reply(&ran?.stdout);
        if let Some(e) = refusal(reply) {
            tracing::info!(host = %host_id, ?reply, "public key not installed");
            return Err(e);
        }
        let outcome = if reply == Some(InstallKeyReply::Present) {
            KeyInstallOutcome::Present
        } else {
            KeyInstallOutcome::Added
        };
        let sign_in = self.try_key(&target, key, host_key).await;
        tracing::info!(host = %host_id, ?outcome, ?sign_in, "public key installed");
        Ok(KeyInstalledDto { outcome, sign_in })
    }

    /// Signs in to `target` with `key` alone, on a connection of its own,
    /// asking the user nothing: `host_key` is the one accepted for the
    /// install, and no other will do. The key is installed by now, so a failure
    /// here is news about the server's settings and not an error.
    async fn try_key(
        &self,
        target: &KeyInstallTargetDto,
        key: SshKey,
        host_key: Option<HostKeyInfo>,
    ) -> KeySignIn {
        let locked = key.passphrase.is_none()
            && matches!(
                keys::import(key.private_openssh.expose_secret(), None),
                Err(KeyError::NeedsPassphrase)
            );
        if locked {
            return KeySignIn::Untested;
        }
        let (Ok(mut params), Some(host_key)) =
            (self.connect_params(target.host_id, 80, 24).await, host_key)
        else {
            return KeySignIn::Untested;
        };
        // Still the confirmed account, whatever sync did meanwhile.
        params.host.clone_from(&target.address);
        params.port = target.port;
        params.username.clone_from(&target.username);
        params.auth = AuthMethod::PrivateKey {
            pem: key.private_openssh,
            passphrase: key.passphrase,
        };
        match self
            .0
            .transport
            .connect(
                &params,
                Arc::new(SameHostKey(host_key)),
                Arc::new(NoPrompter),
            )
            .await
        {
            Ok(_) => KeySignIn::Accepted,
            Err(SshError::AuthFailed) => KeySignIn::Refused,
            Err(e) => {
                tracing::debug!(host = %target.host_id, error = %e, "installed key not tried");
                KeySignIn::Untested
            }
        }
    }
}

#[tauri::command]
pub async fn key_install_target(
    state: State<'_, AppState>,
    key_id: Id,
    host_id: Id,
) -> Result<KeyInstallTargetDto, CmdError> {
    state.key_install_target(key_id, host_id).await
}

#[tauri::command]
pub async fn key_install(
    state: State<'_, AppState>,
    key_id: Id,
    target: KeyInstallTargetDto,
) -> Result<KeyInstalledDto, CmdError> {
    state.key_install(key_id, target).await
}
