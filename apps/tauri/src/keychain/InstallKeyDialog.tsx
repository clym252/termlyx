import { useEffect, useState, type FormEvent } from "react";
import { api } from "../api";
import type { Host, Id, KeyInstalled, KeyInstallTarget, SshKey } from "../api/types";
import { Dialog } from "../ui/Dialog";
import { describeError } from "../ui/errors";

interface InstallKeyDialogProps {
  sshKey: SshKey;
  onClose: () => void;
}

const account = (t: KeyInstallTarget) => `${t.username}@${t.address}`;

const SIGN_IN: Record<KeyInstalled["signIn"], string> = {
  accepted: "A test sign-in with it worked. To use it, pick this key in the host's login.",
  refused:
    "But the server did not accept a sign-in with only this key. It may not allow keys, may want a second " +
    "step, or may ignore the file because other users can write to the home or .ssh folder.",
  untested: "A sign-in with it was not tested.",
};

/**
 * Adds a key's public half to a saved host, like `ssh-copy-id`: pick the
 * host, see exactly which account on which server changes, confirm. The
 * connection uses the host's current login, so its password and host-key
 * prompts open on top of this dialog.
 */
export function InstallKeyDialog({ sshKey, onClose }: InstallKeyDialogProps) {
  const [hosts, setHosts] = useState<Host[] | null>(null);
  const [hostId, setHostId] = useState<Id | "">("");
  const [target, setTarget] = useState<KeyInstallTarget | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState<KeyInstalled | null>(null);

  useEffect(() => {
    api.listEntities("host").then(
      (all) =>
        setHosts(all.sort((a, b) => a.label.localeCompare(b.label, undefined, { sensitivity: "base" }))),
      (e: unknown) => setError(describeError(e)),
    );
  }, []);

  useEffect(() => {
    if (!hostId) return;
    // Only the last picked host's answer counts.
    let current = true;
    api.keyInstallTarget(sshKey.id, hostId).then(
      (t) => current && setTarget(t),
      (e: unknown) => current && setError(describeError(e)),
    );
    return () => {
      current = false;
    };
  }, [hostId, sshKey.id]);

  function pick(id: Id | "") {
    setTarget(null);
    setError(null);
    setHostId(id);
  }

  async function install(e: FormEvent) {
    e.preventDefault();
    if (!target || target.usesKey) return;
    setError(null);
    setBusy(true);
    try {
      setDone(await api.keyInstall(sshKey.id, target));
    } catch (err) {
      setError(describeError(err));
      // The host may have changed under us: show what it is now.
      await api.keyInstallTarget(sshKey.id, target.hostId).then(setTarget, () => setTarget(null));
    } finally {
      setBusy(false);
    }
  }

  if (done && target) {
    return (
      <Dialog title="Install public key" onClose={onClose}>
        <div className="dialog-content">
          <p role="status">
            {done.outcome === "added"
              ? `${sshKey.label} is now installed for ${account(target)}.`
              : `${sshKey.label} was already installed for ${account(target)}. Nothing was changed.`}
          </p>
          <p className={done.signIn === "refused" ? "warning small" : "muted small"}>{SIGN_IN[done.signIn]}</p>
        </div>
        <div className="dialog-actions">
          <button type="button" className="primary" onClick={onClose}>
            Done
          </button>
        </div>
      </Dialog>
    );
  }

  return (
    <Dialog title="Install public key" onClose={busy ? undefined : onClose}>
      <form className="form" onSubmit={(e) => void install(e)}>
        <div className="dialog-content">
          {hosts?.length === 0 ? (
            <p>No hosts yet. Add the server under Hosts first, with a login that works today.</p>
          ) : (
            <label className="field">
              <span>Host</span>
              <select value={hostId} onChange={(e) => pick(e.target.value)} disabled={busy || !hosts}>
                <option value="">Choose a host…</option>
                {hosts?.map((h) => (
                  <option key={h.id} value={h.id}>
                    {h.label === h.address ? h.label : `${h.label} (${h.address})`}
                  </option>
                ))}
              </select>
            </label>
          )}
          {target && (
            <>
              <dl className="key-facts" data-testid="install-target">
                <dt className="muted small">Server</dt>
                <dd className="mono">
                  {target.address}, port {target.port}
                </dd>
                <dt className="muted small">Account</dt>
                <dd className="mono">{target.username}</dd>
                <dt className="muted small">Key</dt>
                <dd>{sshKey.label}</dd>
              </dl>
              {target.usesKey ? (
                <p className="warning small">
                  This host already signs in with this key. To install it, give the host a login that works on the
                  server today, such as a password.
                </p>
              ) : (
                <p className="muted small">
                  Termlyx signs in with the host's current login and adds the public key to ~/.ssh/authorized_keys.
                  Keys already there stay. The private key is not sent.
                </p>
              )}
            </>
          )}
        </div>
        {error && (
          <p role="alert" className="form-error">
            {error}
          </p>
        )}
        <div className="dialog-actions">
          <button type="button" onClick={onClose} disabled={busy}>
            Cancel
          </button>
          <button type="submit" className="primary" disabled={busy || !target || target.usesKey}>
            {busy ? "Installing…" : "Install key"}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
