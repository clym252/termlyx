//! Installing a public key in a server account's `~/.ssh/authorized_keys`,
//! as `ssh-copy-id` does: the command to run there and the reading of its
//! answer. Nothing here talks to a server, and nothing here ever sees a
//! private key.
//!
//! Like the tmux commands (see [`crate::tmux`]), the command is one
//! `exec /bin/sh -c '<fixed script>'` that any login shell parses the same
//! way. The key reaches it as three plain words (type, base64 data, comment)
//! that are rebuilt from the parsed key and hold only characters no shell
//! gives a meaning to, so key text cannot become shell code, and a comment
//! cannot smuggle in a second `authorized_keys` line.

use russh::keys::PublicKey;

use crate::keys::KeyError;

/// Longest comment written to the server.
const MAX_COMMENT: usize = 64;
/// The comment of a key that has none.
const DEFAULT_COMMENT: &str = "termlyx";
/// Starts the script's one line of output. Login shells may print text of
/// their own around it.
const MARKER: &str = "termlyx-key:";

/// Output worth keeping from [`install_key_command`]: the marker line and
/// whatever a chatty login shell prints before it.
pub const INSTALL_KEY_MAX_BYTES: usize = 64 * 1024;

/// What the install script reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKeyReply {
    /// The key was not there; it was appended and read back.
    Added,
    /// The key was there already; nothing was written.
    Present,
    /// The account has no home directory to work in.
    NoHome,
    /// `~/.ssh` could not be created.
    NoSshDir,
    /// `authorized_keys` exists but is not a readable file.
    Unreadable,
    /// `authorized_keys` could not be written.
    Unwritable,
    /// The write reported success but the key is not in the file.
    NotStored,
}

/// The script. `$1 $2` is the key, `$3` its comment.
///
/// * Existing content is only ever appended to, never rewritten, and
///   existing permissions are left alone. New files and folders are private
///   to the account (`umask 077`).
/// * A last line without a newline gets one first, in the same write, so the
///   new key never joins it. If the end cannot be read, a newline is added
///   anyway: a blank line is harmless there.
/// * A key on a commented-out line does not count as present. One with
///   options in front does: `sshd` accepts it, with those limits.
/// * NUL bytes are dropped before `grep`, which would call the file binary.
/// * `restorecon` (SELinux systems) gives a new file the label `sshd` needs.
///
/// No single quote, doubled backslash, `!` or newline: each means something
/// inside a single-quoted word to fish or csh.
const INSTALL_SCRIPT: &str = r#"r() { echo "termlyx-key:$1"; exit 0; }; k="$1 $2"; f=.ssh/authorized_keys; has() { tr -d "\000" 2>/dev/null <"$f" | LC_ALL=C grep -v "^[[:space:]]*#" | LC_ALL=C grep -F -e "$k" >/dev/null; }; umask 077; [ -n "$HOME" ] && cd "$HOME" 2>/dev/null || r no-home; [ -d .ssh ] || mkdir .ssh 2>/dev/null || r no-dir; if [ -e "$f" ]; then [ -f "$f" ] && [ -r "$f" ] || r unreadable; has && r present; fi; n=; if [ -s "$f" ] && [ -n "$(tail -c 1 "$f" 2>/dev/null || echo x)" ]; then n=x; fi; (if [ -n "$n" ]; then printf "\n%s\n" "$k $3"; else printf "%s\n" "$k $3"; fi >>"$f") 2>/dev/null || r unwritable; has || r not-stored; command -v restorecon >/dev/null 2>&1 && restorecon .ssh "$f" >/dev/null 2>&1; r added"#;

/// The command that adds `public_line` (an OpenSSH public key line, `algo
/// base64 [comment]`) to the account's `~/.ssh/authorized_keys` unless it is
/// there. Running it again changes nothing. Read its output with
/// [`parse_install_key_reply`].
///
/// Fails when `public_line` is not exactly one public key.
pub fn install_key_command(public_line: &str) -> Result<String, KeyError> {
    let key = PublicKey::from_openssh(public_line.trim())
        .map_err(|e| KeyError::Parse(format!("not a public key: {e}")))?;
    let line = key
        .to_openssh()
        .map_err(|e| KeyError::Parse(e.to_string()))?;
    let mut words = line.split_ascii_whitespace();
    let (Some(algo), Some(data)) = (words.next(), words.next()) else {
        return Err(KeyError::Parse("not a public key".into()));
    };
    // Holds for every real key. Checked all the same: these two words go to
    // a shell as they are.
    if !algo.bytes().all(is_plain) || !data.bytes().all(|b| is_plain(b) || b"/=".contains(&b)) {
        return Err(KeyError::Unsupported("unexpected key encoding".into()));
    }
    let comment = plain_comment(&words.collect::<Vec<_>>().join(" "));
    Ok(format!(
        "exec /bin/sh -c '{INSTALL_SCRIPT}' termlyx-key {algo} {data} {comment}"
    ))
}

/// A character with no meaning to sh, bash, zsh, csh or fish anywhere in a
/// word.
fn is_plain(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"-_.@+".contains(&b)
}

/// `comment` as one plain word: every run of other characters (spaces and
/// newlines included) becomes one `-`. A comment only helps people tell
/// lines apart, so losing an accent there costs nothing.
fn plain_comment(comment: &str) -> String {
    let mut out = String::new();
    for c in comment.chars() {
        if out.len() >= MAX_COMMENT {
            break;
        }
        match u8::try_from(c) {
            Ok(b) if is_plain(b) => out.push(c),
            _ if out.ends_with('-') => {}
            _ => out.push('-'),
        }
    }
    let out = out.trim_matches('-');
    if out.is_empty() {
        DEFAULT_COMMENT.to_owned()
    } else {
        out.to_owned()
    }
}

/// The script's answer in the command's output. `None` when there is none:
/// the server did not run the script (a router, a Windows server, an account
/// limited to one command).
pub fn parse_install_key_reply(stdout: &[u8]) -> Option<InstallKeyReply> {
    let text = String::from_utf8_lossy(stdout);
    // The last one: a login shell's own output comes first. It may leave
    // its last line open, so the marker need not start a line.
    let (_, reply) = text.lines().rev().find_map(|l| l.rsplit_once(MARKER))?;
    Some(match reply.trim_end() {
        "added" => InstallKeyReply::Added,
        "present" => InstallKeyReply::Present,
        "no-home" => InstallKeyReply::NoHome,
        "no-dir" => InstallKeyReply::NoSshDir,
        "unreadable" => InstallKeyReply::Unreadable,
        "unwritable" => InstallKeyReply::Unwritable,
        "not-stored" => InstallKeyReply::NotStored,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::*;
    use crate::keys::{KeyAlgo, generate};

    fn key(comment: &str) -> String {
        generate(KeyAlgo::Ed25519, comment, None)
            .expect("generate")
            .public_openssh
    }

    /// The three words after the script.
    fn words(command: &str) -> Vec<&str> {
        let (_, args) = command.rsplit_once("' termlyx-key ").expect("args");
        args.split(' ').collect()
    }

    #[test]
    fn script_is_safe_inside_single_quotes_in_every_shell() {
        for bad in ["'", "\\\\", "!", "\n"] {
            assert!(!INSTALL_SCRIPT.contains(bad), "{bad:?}");
        }
        assert!(INSTALL_SCRIPT.contains(MARKER));
    }

    #[test]
    fn command_carries_the_key_as_plain_words() {
        for algo in [KeyAlgo::Ed25519, KeyAlgo::EcdsaP521, KeyAlgo::Rsa2048] {
            let line = generate(algo, "me@laptop", None).unwrap().public_openssh;
            let command = install_key_command(&line).unwrap();
            assert_eq!(words(&command).join(" "), line, "{algo:?}");
        }
    }

    #[test]
    fn a_comment_cannot_carry_code_or_a_second_line() {
        for (comment, want) in [
            ("Chas's laptop", "Chas-s-laptop"),
            ("'; touch /tmp/x; '", "touch-tmp-x"),
            ("$(id) `id` & | > <", "id-id"),
            ("a\nssh-ed25519 AAAA evil", "a-ssh-ed25519-AAAA-evil"),
            ("héllo ✓", "h-llo"),
            ("--", "termlyx"),
            ("", "termlyx"),
        ] {
            assert_eq!(plain_comment(comment), want, "{comment:?}");
        }
        assert_eq!(plain_comment(&"x".repeat(500)).len(), MAX_COMMENT);

        let command = install_key_command(&key("a b; reboot")).unwrap();
        assert_eq!(words(&command).len(), 3, "{command}");
        assert_eq!(words(&command)[2], "a-b-reboot");
    }

    #[test]
    fn only_one_public_key_is_accepted() {
        let private = generate(KeyAlgo::Ed25519, "", None).unwrap();
        for bad in [
            "",
            "hello",
            "ssh-ed25519",
            "ssh-ed25519 notbase64!",
            private.private_openssh.expose_secret(),
        ] {
            assert!(install_key_command(bad).is_err());
        }
        // Options before a key are not a key.
        assert!(install_key_command(&format!("command=\"id\" {}", key("x"))).is_err());
        // Two lines never become two lines on the server.
        if let Ok(command) = install_key_command(&format!("{}\n{}", key("a"), key("b"))) {
            assert_eq!(words(&command).len(), 3, "{command}");
        }
    }

    #[test]
    fn reply_is_found_among_a_login_shells_own_output() {
        use InstallKeyReply::*;
        for (out, want) in [
            ("termlyx-key:added\n", Some(Added)),
            (
                "Welcome!\nno newline termlyx-key:present\r\n",
                Some(Present),
            ),
            ("termlyx-key:no-home\n", Some(NoHome)),
            ("termlyx-key:no-dir\n", Some(NoSshDir)),
            ("termlyx-key:unreadable\n", Some(Unreadable)),
            ("termlyx-key:unwritable\n", Some(Unwritable)),
            ("termlyx-key:not-stored\n", Some(NotStored)),
            ("termlyx-key:other\n", None),
            ("% Invalid input detected at '^' marker.\n", None),
            ("", None),
        ] {
            assert_eq!(parse_install_key_reply(out.as_bytes()), want, "{out:?}");
        }
    }

    /// Runs the command through real shells against throwaway home folders.
    #[cfg(unix)]
    mod shells {
        use super::*;
        use std::os::unix::fs::PermissionsExt;
        use std::path::{Path, PathBuf};
        use std::process::Command;
        use std::sync::atomic::{AtomicUsize, Ordering};

        fn login_shells() -> Vec<&'static str> {
            [
                "/bin/sh",
                "/bin/bash",
                "/bin/zsh",
                "/bin/dash",
                "/bin/tcsh",
                "/usr/bin/fish",
                "/opt/homebrew/bin/fish",
            ]
            .into_iter()
            .filter(|p| Path::new(p).exists())
            .collect()
        }

        /// A throwaway home folder, removed on drop.
        struct Home(PathBuf);

        impl Drop for Home {
            fn drop(&mut self) {
                std::fs::remove_dir_all(&self.0).ok();
            }
        }

        impl Home {
            fn new() -> Self {
                static NEXT: AtomicUsize = AtomicUsize::new(0);
                let n = NEXT.fetch_add(1, Ordering::Relaxed);
                let dir =
                    std::env::temp_dir().join(format!("tether-ak-{}-{n}", std::process::id()));
                std::fs::create_dir(&dir).unwrap();
                Self(dir)
            }
            /// A home whose `authorized_keys` holds `content`.
            fn with(content: &[u8]) -> Self {
                let home = Self::new();
                std::fs::create_dir(home.0.join(".ssh")).unwrap();
                std::fs::write(home.file(), content).unwrap();
                home
            }
            fn file(&self) -> PathBuf {
                self.0.join(".ssh/authorized_keys")
            }
            fn read(&self) -> String {
                std::fs::read_to_string(self.file()).unwrap()
            }
            fn run(&self, shell: &str, command: &str) -> Option<InstallKeyReply> {
                let out = Command::new(shell)
                    .args(["-c", command])
                    .env("HOME", &self.0)
                    .current_dir("/")
                    .output()
                    .unwrap();
                assert!(out.status.success(), "{shell}: {out:?}");
                parse_install_key_reply(&out.stdout)
            }
        }

        fn mode(path: &Path) -> u32 {
            std::fs::metadata(path).unwrap().permissions().mode() & 0o777
        }

        #[test]
        fn adds_once_and_makes_private_files() {
            let line = key("me@laptop");
            let command = install_key_command(&line).unwrap();
            for shell in login_shells() {
                let home = Home::new();
                assert_eq!(home.run(shell, &command), Some(InstallKeyReply::Added));
                assert_eq!(home.read(), format!("{line}\n"), "{shell}");
                assert_eq!(mode(&home.file()), 0o600, "{shell}");
                assert_eq!(mode(home.file().parent().unwrap()), 0o700, "{shell}");
                assert_eq!(home.run(shell, &command), Some(InstallKeyReply::Present));
                assert_eq!(home.read(), format!("{line}\n"), "{shell}");
            }
        }

        #[test]
        fn keeps_what_is_there() {
            let line = key("new");
            let command = install_key_command(&line).unwrap();
            let other = key("other");
            for shell in login_shells() {
                for (before, joint) in [
                    (format!("{other}\n"), ""),
                    // No newline at the end: the key must not join that line.
                    (other.clone(), "\n"),
                    // A key that was commented out is not installed.
                    (format!("# {line}\n"), ""),
                    (format!("{other}\r\n\0\n"), ""),
                    (String::new(), ""),
                ] {
                    let home = Home::with(before.as_bytes());
                    std::fs::set_permissions(home.file(), std::fs::Permissions::from_mode(0o644))
                        .unwrap();
                    assert_eq!(home.run(shell, &command), Some(InstallKeyReply::Added));
                    let want = format!("{before}{joint}{line}\n");
                    assert_eq!(home.read(), want, "{shell}, {before:?}");
                    assert_eq!(mode(&home.file()), 0o644, "{shell}");
                    assert_eq!(home.run(shell, &command), Some(InstallKeyReply::Present));
                    assert_eq!(home.read(), want, "{shell}, {before:?}");
                }
            }
        }

        #[test]
        fn a_key_with_options_or_another_comment_counts_as_present() {
            let line = key("mine");
            let command = install_key_command(&line).unwrap();
            let bare = line.rsplit_once(' ').unwrap().0;
            for before in [
                format!("from=\"10.0.0.*\" {line}\n"),
                format!("{bare} old name\n"),
                format!("  {bare}"),
            ] {
                let home = Home::with(before.as_bytes());
                assert_eq!(
                    home.run("/bin/sh", &command),
                    Some(InstallKeyReply::Present)
                );
                assert_eq!(home.read(), before);
            }
        }

        #[test]
        fn a_linked_file_stays_a_link() {
            let line = key("k");
            let command = install_key_command(&line).unwrap();
            let home = Home::with(b"");
            let real = home.0.join("dotfiles-keys");
            std::fs::rename(home.file(), &real).unwrap();
            std::os::unix::fs::symlink(&real, home.file()).unwrap();
            assert_eq!(home.run("/bin/sh", &command), Some(InstallKeyReply::Added));
            assert!(home.file().symlink_metadata().unwrap().is_symlink());
            assert_eq!(std::fs::read_to_string(real).unwrap(), format!("{line}\n"));
        }

        #[test]
        fn says_what_is_in_the_way() {
            let command = install_key_command(&key("k")).unwrap();
            for shell in login_shells() {
                // `.ssh` is a file.
                let home = Home::new();
                std::fs::write(home.0.join(".ssh"), "").unwrap();
                assert_eq!(home.run(shell, &command), Some(InstallKeyReply::NoSshDir));
                // `authorized_keys` is a folder.
                let home = Home::new();
                std::fs::create_dir_all(home.file()).unwrap();
                assert_eq!(home.run(shell, &command), Some(InstallKeyReply::Unreadable));
                // It cannot be written (a link into a folder that is not
                // there, so this holds for root too).
                let home = Home::with(b"");
                std::fs::remove_file(home.file()).unwrap();
                std::os::unix::fs::symlink("/nonexistent/keys", home.file()).unwrap();
                assert_eq!(home.run(shell, &command), Some(InstallKeyReply::Unwritable));
            }
            let out = Command::new("/bin/sh")
                .args(["-c", &command])
                .env("HOME", "/nonexistent")
                .output()
                .unwrap();
            assert_eq!(
                parse_install_key_reply(&out.stdout),
                Some(InstallKeyReply::NoHome)
            );
        }
    }
}
