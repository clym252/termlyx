# Roadmap

Updated: 2026-12-03
Goal: a self-hosted SSH client with end-to-end encrypted sync that runs on
every desk and phone you use, and a sync server anyone can run with one
binary or one container.

Work is taken from this file in order. What has shipped is in
[CHANGELOG.md](CHANGELOG.md); how a release is made is in
[RELEASING.md](RELEASING.md).

## ✅ Desktop app and sync (done, 0.1.0 on 2026-11-23)
- [x] Rust core: vault crypto (format v1), sync protocol v1, SSH, SFTP, port forwarding
- [x] Mac and Windows app (Tauri 2, React, xterm.js)
- [x] Sync server: one binary and SQLite, Docker image, install scripts
- [x] Signed and notarized Mac app, Windows installer, auto-update, SBOM

## ✅ Security fixes (0.1.1 on 2026-11-24, 0.1.2 merged 2026-11-28)
- [x] 0.1.1: sync security fix
- [x] 0.1.2: app, vault and sync server hardening (see the changelog)
- [ ] 0.1.3 published (carries 0.1.2, whose release build failed)

## 🟡 Cheap pipeline, clean queue (now)
- [x] `dev` branch: work merges there on local checks; `main` takes releases only
- [x] Full CI matrix only on release pull requests; docs, website and Markdown changes skip it
- [x] CodeQL weekly and on release pull requests, from a workflow file
- [x] Dependency updates grouped weekly per ecosystem, into `dev`
- [x] The open dependency updates applied in one batch
- [x] First release through the new flow

## ⚪ Phones in the stores
- [ ] iOS on TestFlight ([docs/store-release.md](docs/store-release.md))
- [ ] Android on Play internal testing
- [ ] Real-device checks on iPhone, iPad and an Android phone
- [ ] iOS simulator build becomes a required CI check

## ⚪ Linux desktop
- [ ] Linux app packages: deb, rpm, AppImage, tested on Linux
- [ ] Password unlock when no Linux keychain is available
- [ ] Throughput measured on Windows and Linux

## ⚪ RDP and power features
- [ ] RDP
- [ ] Jump hosts, proxies, agent forwarding
- [ ] Snippets, broadcast input, session logs, serial
- [ ] Mosh (needs a licence decision first: it is GPLv3)

## ⚪ Later
- [ ] Shared vaults for teams
- [ ] Sync server safe on the open internet (ACME certificates, TOTP)
- [ ] Rotate the vault key when a device is revoked or the master password changes
