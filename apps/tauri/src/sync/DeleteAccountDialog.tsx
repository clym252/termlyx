import { useState, type FormEvent } from "react";
import { api } from "../api";
import { field } from "../vault/password";
import { Dialog } from "../ui/Dialog";
import { SyncProblem } from "./SyncProblem";
import { problemFromError, type Problem } from "./status";

/**
 * Settings → Sync → "Delete sync account": deletes the account on the sync
 * server for good (every device, session and synced record), then turns sync
 * off here. The local vault stays. The user types the account name to confirm
 * and the master password to prove it; the password field is uncontrolled and
 * cleared after every attempt. Required by both app stores for any app that
 * creates accounts.
 */
export function DeleteAccountDialog({
  username,
  onClose,
  onDeleted,
}: {
  username: string;
  onClose: () => void;
  onDeleted: () => void;
}) {
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busy, setBusy] = useState(false);
  const [typed, setTyped] = useState("");
  const confirmed = typed.trim() === username;

  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (!confirmed) return;
    const form = e.currentTarget;
    const password = field(new FormData(form), "password");
    if (!password) {
      setProblem({ message: "Enter your master password.", hint: null, severe: false });
      return;
    }
    setProblem(null);
    setBusy(true);
    try {
      await api.sync.deleteAccount(password);
      form.reset();
      onDeleted();
    } catch (err) {
      const input = form.elements.namedItem("password");
      if (input instanceof HTMLInputElement) input.value = "";
      setProblem(problemFromError(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog title="Delete sync account" onClose={busy ? undefined : onClose}>
      <form className="form" onSubmit={(e) => void submit(e)}>
        <div className="dialog-content">
          <p>
            This deletes the account <strong>{username}</strong> from your sync server for good: every device, sign-in
            and synced copy of your vault. Your other devices stop syncing.
          </p>
          <p>The vault on this device stays as it is. It can't be undone.</p>
          <label className="field">
            <span>Type the account name to confirm</span>
            <input
              name="confirm"
              autoComplete="off"
              autoCapitalize="off"
              spellCheck={false}
              value={typed}
              onChange={(e) => setTyped(e.target.value)}
              autoFocus
            />
          </label>
          <label className="field">
            <span>Master password</span>
            <input name="password" type="password" autoComplete="current-password" />
          </label>
        </div>
        {problem && <SyncProblem problem={problem} />}
        <div className="dialog-actions">
          <button type="button" onClick={onClose} disabled={busy}>
            Cancel
          </button>
          <button type="submit" className="danger" disabled={busy || !confirmed}>
            {busy ? "Deleting…" : "Delete account"}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
