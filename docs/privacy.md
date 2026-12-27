# Termlyx Privacy Policy

Effective [date].

Termlyx is an SSH client for iOS, Android, macOS, Windows and Linux, made by
[developer legal name] ("I", "me"). This policy explains what happens to your
information when you use the Termlyx apps. Questions: chaslabs@clym.ca.

## Summary

I don't collect, receive, store or sell your data. Termlyx has no ads, no
analytics of its own and no crash reporting. I don't run any server that your
data goes to. On Android, the QR code scanner uses a Google component that
sends limited technical data to Google, described below.

## Data stored on your device

The hosts, user names, passwords, SSH keys, snippets, known host keys and
settings you add are kept on your device in an encrypted vault. The vault is
encrypted with a key derived from your master password. Nobody, including me,
can read it without your master password or your recovery key.

If you turn on quick unlock, Termlyx keeps an unlock key in your device's
secure storage (Keychain on Apple devices, Android Keystore, Windows
Credential Manager or the Linux secret service). On iOS this key stays on the
device and is not copied to iCloud Keychain.

## Backups

- Android: Termlyx excludes its data from Google cloud backup and
  device-to-device transfer.
- iOS: your device's iCloud or computer backup may include the vault file. It
  stays encrypted; the quick-unlock key is not included.
- Desktop: the vault is included in whatever backups you make of your
  computer, still encrypted.

## Network connections

- **SSH and SFTP servers.** Termlyx connects only to servers you add, when you
  start a terminal, file transfer or port forward, or install a key. Those servers see your IP
  address and whatever you send them; they are run by you or by whoever you
  choose.
- **Sync (optional).** If you turn on sync, Termlyx exchanges your vault with
  a Termlyx sync server that you or your organization runs. Your vault is
  encrypted on your device before it is sent. The server stores your account
  user name, a password check value (not your password), your device names
  and platform, when each device was added and last seen, and your vault
  records in encrypted form with their type and timestamps. Its request log
  holds the request id, method, route, status and timing, and nothing else. I
  don't operate a sync server and have no access to yours.
- **Update checks (desktop only).** The desktop apps check GitHub for a new
  version when they start, unless you turn this off in Settings. GitHub
  receives your IP address and the request, under
  [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).
  Nothing is installed without asking you. The iOS and Android apps don't
  check for updates themselves; the stores handle that.

Termlyx makes no other network connections.

## Android QR scanner (Google ML Kit)

The Android app scans the QR code that adds a device to your sync with
Google's ML Kit, part of Google Play services. The camera image is processed
on your device. ML Kit sends Google device information (such as model and OS
version), app information (package name and version) and performance data,
encrypted in transit, for diagnostics. See
[Google's ML Kit data disclosure](https://developers.google.com/ml-kit/android-data-disclosure).
If you'd rather avoid this, paste the code instead of scanning it.

## Permissions

- Camera: only to scan the QR code that adds a device to your sync. Images
  are not stored or sent.
- Face ID, Touch ID or fingerprint: optional, to unlock your vault. Your
  device's operating system does the check; Termlyx never receives biometric
  data.
- Local network (iOS): to reach SSH servers on your local network.
- Clipboard: to copy and paste in the terminal when you choose to.
- Notifications and foreground service (Android): only while "Keep sessions
  alive" is on, to keep your SSH sessions connected in the background and
  show that they're running.

## Sharing

I don't share or sell your information, because I don't receive it. Apple and
Google run the stores you download Termlyx from, under their own privacy
policies.

## Deleting your data

- Uninstalling Termlyx deletes its data from that device (on iOS, also delete
  any device backups you no longer want).
- **Settings → Sync → Delete sync account** deletes your sync account from
  your sync server: every device, sign-in and synced copy of your vault. The
  vault on the device you use stays. Your server's admin can also delete it.
- **Settings → Sync → Turn off sync on this device** removes only this
  device's sign-in. Your local vault stays.

## Children

Termlyx is a tool for system administrators and developers. It is not
directed at children under 13, and I don't knowingly collect information from
anyone.

## Security

The vault key is derived from your master password with Argon2id, and the
vault is encrypted with authenticated encryption; the details are in
[docs/crypto.md](crypto.md). Report security issues privately through
[GitHub security advisories](https://github.com/clym252/termlyx/security/advisories/new).

## Changes

If this policy changes, I'll post the new version at this address with a new
effective date.

## Contact

[developer legal name], [city, province, country]. Email: chaslabs@clym.ca.
