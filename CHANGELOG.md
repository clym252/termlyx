# Changelog

Versions are plain `X.Y.Z`, the same on every platform. Termlyx is in beta
while the version starts with 0.

## Unreleased

Vault format v2. Update the sync server before the apps: the server needs
migration 0006 and the new endpoint. Older apps keep working with it.

- Vault: the vault key is now also wrapped under the account secret, so a
  sync server can no longer hand a joining device a vault key of its own.
  Existing vaults add this wrap on their next unlock and upload it once.
- Add device: the code now carries a check of the vault key, and both
  devices show a 16-character safety code to compare. Update the joining
  device too: an older app does not read the new code.
- Server: migration 0006 adds the stored wrap; `PUT /v1/account/vault-wrap`
  takes it once from a signed-in device.

Security fixes from a code review. Update the sync server too if it sits
behind a reverse proxy (see `trusted_proxies` in `docs/self-host.md`).

- App: revealing a secret in a sync conflict asks for the master password.
- App: channels the server opens without being asked are refused.
- Vault: a timestamp from the server can move the local clock at most 30
  minutes ahead, so a bad clock can no longer block pushes.
- Vault: rejoining refuses server material whose sealed vault key differs
  from the one this device holds.
- Server: `TERMLYX_TRUSTED_PROXIES` lets the per-IP rate limit see the real
  client behind a reverse proxy. Off by default.
- Keys: install a key's public half on a saved server, from Edit key or right
  after generating it. Termlyx shows the server and account first, adds the key
  to `~/.ssh/authorized_keys` once, keeps what is there, and tests a sign-in.
- Keys: Generate key warns on ECDSA P-256 and RSA 2048; Ed25519 stays the
  default.
- Dependencies: the npm group (vite 8.4.1, vitest 5.1.2, playwright 1.65.2,
  plugin-dialog 2.9.0, react-resizable-panels 4.27.0).

- Licence: Termlyx moves from Apache-2.0 to the PolyForm Noncommercial
  License 1.0.0. Personal and other noncommercial use stays free; commercial
  use needs a commercial licence (COMMERCIAL.md). 0.1.3 and earlier stay
  under Apache-2.0. The vendored russh stays Apache-2.0.

## 0.1.3 (2026-12-03)

Everything in 0.1.2, which was tagged but never published because its release
build failed, plus dependency updates.

- Dependencies: tauri 2.12.5, tokio-tungstenite 0.30, webpki-roots 1.0,
  curve25519-dalek 5.1.0 (RUSTSEC-2026-0620; released builds never enabled
  the affected AVX-512 code), react-resizable-panels 4.24.3 and smaller ones.
- Release: the SBOM job creates its output folder.

## 0.1.2 (2026-11-28, not published)

Security hardening for the app, the vault and the sync server. Update the
sync server first: a 0.1.2 app joining an unpinned server with a short code
asks for a server update when the server is older.

- App: exporting a private key asks for the master password again. On
  desktop the key is saved straight to a file (owner-only on Unix) and never
  touches the clipboard; on phones and tablets the clipboard copy is cleared
  after 60 seconds. The vault locks after 30 minutes away by default on
  desktop too (a stored choice, Never included, is kept).
  OSC 8 links from the remote are ignored instead of prompting.
- Vault: the biometric enrollment state is bound to the device wrap. On
  Unix, the data directory and vault files are owner-only.
- Sync: an unpinned short code is bound to the address you typed, so a
  look-alike server cannot relay it. Connection errors name the address and
  the reason.
- Server: per-vault storage quota (`TERMLYX_VAULT_QUOTA_MB`, default 256 MiB,
  0 for no limit);
  an account's own devices get through a username lockout; unknown usernames
  are harder to tell apart at prelogin; a reused, replaced refresh token
  revokes the device; refresh checks the token before taking the write lock.
  A self-signed server refuses unpinned short-code proofs unless
  `TERMLYX_BEHIND_PROXY` is set.
- Self-hosting: the systemd unit and compose file sandbox the server, and the
  released `compose.yml` pins the server image by digest.
- Release: installers are also published as `Termlyx_universal.dmg` and
  `Termlyx_x64-setup.exe`, so `releases/latest/download/` links always get
  the newest version. The SBOM is built in its own read-only job.
- Dependencies: axum-server 0.9.2, ssh2-config 0.9.0.

## 0.1.1 (2026-11-24)

Security fix for sync. Update every device that syncs.

- Sync: a record from the server is now stored only if it decrypts with your
  vault key. A server could otherwise swap one record's encrypted contents
  for another's, or for garbage. Rejected records are logged and skipped, and
  an unsynced local edit of the same record wins. Tombstones and replays of
  older versions are not checked yet; see
  [docs/crypto.md](docs/crypto.md#what-a-dishonest-server-can-do).
- Dependencies: cookie 0.18.3 (RUSTSEC-2026-0594).
- Build: Rust 1.100.0; the server image builds on `rust:1.100.0-trixie`.

## 0.1.0 (2026-11-23)

First public beta: SSH terminal workspace, dual-pane SFTP, port forwarding,
encrypted vault, optional self-hosted end-to-end-encrypted sync, signed Mac
app and unsigned Windows installer, in-app update check.

- macOS: universal DMG, Developer ID signed, notarized and stapled.
- Windows 10/11 x64: per-user installer, not code-signed yet.
- Sync server: Docker image `ghcr.io/clym252/termlyx-server` (signed with
  cosign) and static Linux binaries for x86_64 and aarch64.
- iOS and Android builds are not distributed yet.
