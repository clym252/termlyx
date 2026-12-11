//! Vault format v2 over a real server: the add-device code's key check, the
//! account's vault key wrap, and the upgrade of an account made before v2.

mod common;

use common::*;
use core_sync::flows;
use tether_server::testing::{TestServer, spawn_tls};

/// The server's stored wrap, read straight from its database.
fn server_wrap(srv: &TestServer) -> Option<Vec<u8>> {
    let db = rusqlite::Connection::open(srv.dir.path().join("tether.db")).unwrap();
    db.query_row("SELECT vault_key_by_account FROM accounts", [], |r| {
        r.get(0)
    })
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_v2_code_proves_the_joined_key() {
    let srv = spawn_tls().await;
    let dir = tempfile::tempdir().unwrap();
    let mut a = local_device(dir.path(), "a");
    enable(&srv, &mut a).await;
    // Turning sync on sent the wrap with the account.
    assert_eq!(server_wrap(&srv), a.with(|v| v.vault_key_wrap().unwrap()));

    let code = link_code(&srv, &a).await;
    let check = code.vault_check.expect("an unlocked vault makes a v2 code");
    assert_eq!(check, a.with(|v| v.vault_key_check().unwrap()));

    let mut b = blank_device(dir.path(), "b");
    let joined = flows::join_with_code(&b.vault, b.tokens(), &code, USER, pw(PW), false)
        .await
        .unwrap();
    assert!(joined.key_proven);
    assert_eq!(
        flows::safety_code(&b.vault).await.unwrap(),
        flows::safety_code(&a.vault).await.unwrap()
    );
    b.start();
    b.settle().await;
    a.stop().await;
    b.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_whose_check_differs_is_refused() {
    let srv = spawn_tls().await;
    let dir = tempfile::tempdir().unwrap();
    let mut a = local_device(dir.path(), "a");
    enable(&srv, &mut a).await;
    let mut code = link_code(&srv, &a).await;
    code.vault_check = Some([0x5a; 16]);
    let b = blank_device(dir.path(), "b");
    let err = flows::join_with_code(&b.vault, b.tokens(), &code, USER, pw(PW), false)
        .await
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("does not match the add-device code"),
        "{err}"
    );
    assert!(!b.with(|v| v.is_initialized()));
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_account_from_before_v2_gets_the_wrap_on_unlock() {
    let srv = spawn_tls().await;
    let dir = tempfile::tempdir().unwrap();
    let mut a = local_device(dir.path(), "a");
    enable(&srv, &mut a).await;
    // As if the account was registered by an older app.
    rusqlite::Connection::open(srv.dir.path().join("tether.db"))
        .unwrap()
        .execute("UPDATE accounts SET vault_key_by_account = NULL", [])
        .unwrap();
    assert_eq!(server_wrap(&srv), None);

    a.with(|v| v.lock());
    a.with(|v| v.unlock(pw(PW)).unwrap());
    a.handle().notify_unlocked();
    let mine = a.with(|v| v.vault_key_wrap().unwrap());
    eventually("the wrap is uploaded on unlock", || {
        server_wrap(&srv) == mine
    })
    .await;

    // A device that joined without proof adopts it and is then proven.
    let mut b = join(&srv, dir.path(), "b", &a).await;
    assert!(!b.with(|v| v.vault_key_unconfirmed().unwrap()));
    a.stop().await;
    b.stop().await;
}
