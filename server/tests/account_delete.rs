//! `POST /v1/account/delete`: a signed-in device deletes its account.

mod common;

use std::time::Duration;

use common::*;
use core_proto::{AccountDeleteReq, ErrorCode, Event};

const WAIT: Duration = Duration::from_secs(5);

fn delete_req(key: &[u8]) -> AccountDeleteReq {
    AccountDeleteReq {
        auth_key: key.to_vec(),
    }
}

#[tokio::test]
async fn the_owner_deletes_the_account_and_every_device_is_cut_off() {
    let srv = spawn().await;
    let a = register(&srv, "alice").await;
    let second = add_device(&srv, &a, "Laptop").await;
    push_ok(
        &srv,
        &a.tokens.access_token,
        vec![item(row(&new_id(), "host", now_ms(), b"sealed"), None)],
    )
    .await;
    let mut theirs = ws_connect(&srv, &second.access_token).await;

    let res = post_auth(
        &srv,
        "/v1/account/delete",
        &a.tokens.access_token,
        Some(&delete_req(&a.auth_key)),
    )
    .await;
    assert_eq!(res.status, 204, "{}", String::from_utf8_lossy(&res.body));

    assert_eq!(
        ws_next(&mut theirs, WAIT).await,
        WsNext::Event(Event::Revoked)
    );
    for token in [&a.tokens.access_token, &second.access_token] {
        let res = get_auth(&srv, "/v1/devices", token).await;
        assert_eq!(res.status, 401, "{}", String::from_utf8_lossy(&res.body));
    }
    // The name is free again.
    register(&srv, "alice").await;
}

#[tokio::test]
async fn a_wrong_key_deletes_nothing() {
    let srv = spawn().await;
    let a = register(&srv, "bob").await;

    let res = post_auth(
        &srv,
        "/v1/account/delete",
        &a.tokens.access_token,
        Some(&delete_req(&[7; 32])),
    )
    .await;
    assert_err(&res, 401, ErrorCode::Unauthorized);
    let res = get_auth(&srv, "/v1/devices", &a.tokens.access_token).await;
    assert_eq!(res.status, 200, "{}", String::from_utf8_lossy(&res.body));
}

#[tokio::test]
async fn a_malformed_key_is_a_bad_request() {
    let srv = spawn().await;
    let a = register(&srv, "carol").await;
    let res = post_auth(
        &srv,
        "/v1/account/delete",
        &a.tokens.access_token,
        Some(&delete_req(&[1; 5])),
    )
    .await;
    assert_err(&res, 400, ErrorCode::BadRequest);
}

#[tokio::test]
async fn a_session_is_required() {
    let srv = spawn().await;
    let a = register(&srv, "dave").await;
    let res = srv
        .post_json("/v1/account/delete", &delete_req(&a.auth_key))
        .await;
    assert_err(&res, 401, ErrorCode::Unauthorized);
}

#[tokio::test]
async fn deleting_one_account_leaves_the_others() {
    let srv = spawn().await;
    let a = register(&srv, "erin").await;
    let b = register_with(&srv, "frank", 2, 2).await;
    let res = post_auth(
        &srv,
        "/v1/account/delete",
        &a.tokens.access_token,
        Some(&delete_req(&a.auth_key)),
    )
    .await;
    assert_eq!(res.status, 204);
    let res = get_auth(&srv, "/v1/devices", &b.tokens.access_token).await;
    assert_eq!(res.status, 200);
}
