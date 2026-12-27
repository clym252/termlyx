//! Deleting an account for good: from a signed-in device
//! (`POST /v1/account/delete`) or by the server's admin
//! (`termlyx-server users delete`). Both remove the same rows.
//!
//! The device route proves the master password as well as the session (the
//! same check and lockout as a sign-in), so a stolen session token alone
//! cannot delete an account. Every device of the account is told it was
//! revoked; the username can be registered again afterwards.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use core_proto::{AccountDeleteReq, Event};
use sqlx::SqliteConnection;

use crate::accounts::fixed;
use crate::auth::{self, AuthDevice, Secret};
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::state::{AppState, Target};

/// Deletes the account `account_id` and everything it owns: tokens, add-device
/// links, devices, the vault's records and sequence, then the account row.
/// Shared rows (invites, `meta`) stay. Runs inside the caller's write
/// transaction, so all of it goes or none of it does.
///
/// Explicit deletes, children first: `records` and `vault_seq` have no foreign
/// key, and the rest must not depend on `foreign_keys` being on.
pub(crate) async fn delete_account_rows(
    conn: &mut SqliteConnection,
    account_id: &str,
    vault_id: &str,
) -> Result<(), sqlx::Error> {
    for sql in [
        "DELETE FROM access_tokens WHERE account_id = ?1",
        "DELETE FROM refresh_tokens WHERE device_id IN \
         (SELECT id FROM devices WHERE account_id = ?1)",
        "DELETE FROM link_tokens WHERE account_id = ?1",
        "DELETE FROM devices WHERE account_id = ?1",
    ] {
        sqlx::query(sql)
            .bind(account_id)
            .execute(&mut *conn)
            .await?;
    }
    for sql in [
        "DELETE FROM records WHERE vault_id = ?",
        "DELETE FROM vault_seq WHERE vault_id = ?",
    ] {
        sqlx::query(sql).bind(vault_id).execute(&mut *conn).await?;
    }
    sqlx::query("DELETE FROM accounts WHERE id = ?")
        .bind(account_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// `POST /v1/account/delete`: `204` once the account is gone. A wrong
/// `authKey` is `401 unauthorized` and counts toward the lockout.
async fn delete_account(
    State(st): State<AppState>,
    auth: AuthDevice,
    Json(req): Json<AccountDeleteReq>,
) -> ApiResult<StatusCode> {
    let key = fixed::<32>("authKey", &req.auth_key)?;
    // Deleting is never refused for an old client: it writes nothing a newer
    // device could misread, and an account must always be deletable.
    let rev = auth::verify_account_key(&st, &auth.account_id, key, Secret::Auth, None).await?;

    let mut tx = db::begin_write(&st.db).await?;
    // The key checked above must still be the one in force: a password change
    // in between bumps the revision and makes this a conflict.
    let current: Option<i64> = sqlx::query_scalar("SELECT account_rev FROM accounts WHERE id = ?")
        .bind(&auth.account_id)
        .fetch_optional(&mut *tx)
        .await?;
    match current {
        Some(r) if r == rev => {}
        Some(_) => {
            return Err(ApiError::new(
                core_proto::ErrorCode::Conflict,
                "the account changed on another device; refresh and try again",
            ));
        }
        None => return Err(ApiError::of(core_proto::ErrorCode::Unauthorized)),
    }
    delete_account_rows(&mut tx, &auth.account_id, &auth.vault_id).await?;
    tx.commit().await?;

    tracing::info!(account = %auth.account_id, device = %auth.device_id, "account deleted by its owner");
    // Every connected device (this one included) stops syncing; their event
    // sockets close at the next check since their device rows are gone.
    st.events
        .publish(&auth.vault_id, Target::All, Event::Revoked);
    Ok(StatusCode::NO_CONTENT)
}

/// Routes of this module.
pub fn routes() -> axum::Router<AppState> {
    axum::Router::new().route("/v1/account/delete", post(delete_account))
}
