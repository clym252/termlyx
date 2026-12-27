import { useId, useState, type FormEvent } from "react";
import { api } from "../api";
import type { KeyAlgo, SshKey } from "../api/types";
import { copyText } from "../ui/clipboard";
import { Dialog } from "../ui/Dialog";
import { describeError } from "../ui/errors";
import { InstallKeyDialog } from "./InstallKeyDialog";

const ALGORITHMS: { value: KeyAlgo; label: string }[] = [
  { value: "ed25519", label: "Ed25519 (recommended)" },
  { value: "ecdsaP256", label: "ECDSA P-256" },
  { value: "ecdsaP384", label: "ECDSA P-384" },
  { value: "ecdsaP521", label: "ECDSA P-521" },
  { value: "rsa2048", label: "RSA 2048 (legacy)" },
  { value: "rsa4096", label: "RSA 4096" },
];

/**
 * Choices that still work but are best avoided for a new key. A warning
 * only: some servers and hardware tokens still need these.
 */
const WARNINGS: Partial<Record<KeyAlgo, string>> = {
  ecdsaP256:
    "A December 2026 NSA advisory urges moving off P-256, and Chrome stops " +
    "trusting P-256 certificate authorities on March 15, 2027. Pick Ed25519 or RSA 4096 for a new " +
    "key unless a server needs P-256.",
  rsa2048:
    "RSA 2048 is weaker than the other choices and NIST plans to retire it after 2030. Pick Ed25519 " +
    "or RSA 4096 unless an older server needs it.",
};

function isKeyAlgo(v: string): v is KeyAlgo {
  return ALGORITHMS.some((a) => a.value === v);
}

interface GenerateKeyDialogProps {
  onClose: () => void;
  /** A key was created (the dialog stays open to show it). */
  onGenerated: () => void;
}

/**
 * Generates a key pair in the backend. Only the public half comes back: the
 * dialog then shows the fingerprint and offers the public key to copy or to
 * install on a host. The
 * optional passphrase is read from the form at submit and the form is
 * reset; it is never held in React state.
 */
export function GenerateKeyDialog({ onClose, onGenerated }: GenerateKeyDialogProps) {
  const algoId = useId();
  const [algo, setAlgo] = useState<KeyAlgo>("ed25519");
  const [label, setLabel] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [created, setCreated] = useState<SshKey | null>(null);
  const [note, setNote] = useState("Key generated");
  const [installing, setInstalling] = useState(false);

  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const form = e.currentTarget;
    if (!label.trim()) {
      setError("Enter a label for the key.");
      return;
    }
    const passphrase = String(new FormData(form).get("passphrase") ?? "");
    form.reset();
    setError(null);
    setBusy(true);
    try {
      const key = await api.keyGenerate(algo, label.trim(), passphrase || undefined);
      setCreated(key);
      onGenerated();
    } catch (err) {
      setError(describeError(err));
    } finally {
      setBusy(false);
    }
  }

  async function copyPublic(key: SshKey) {
    setNote((await copyText(key.publicOpenssh)) ? "Public key copied" : "Could not copy. Use Edit key to select it.");
  }

  if (created) {
    return (
      <>
        <Dialog title="Generate key" onClose={onClose}>
          <div className="dialog-content">
            <p role="status">{note}</p>
            <dl className="key-facts">
              <dt className="muted small">Label</dt>
              <dd>{created.label}</dd>
              <dt className="muted small">Type</dt>
              <dd>{created.algorithm}</dd>
              <dt className="muted small">Fingerprint</dt>
              <dd className="mono fingerprint" data-testid="fingerprint">
                {created.fingerprint}
              </dd>
            </dl>
            <p className="muted small">A server lets you sign in with this key once its public key is installed there.</p>
            <div className="row">
              <button type="button" onClick={() => setInstalling(true)}>
                Install on a server…
              </button>
            </div>
          </div>
          <div className="dialog-actions">
            <button type="button" onClick={() => void copyPublic(created)}>
              Copy public key
            </button>
            <button type="button" className="primary" onClick={onClose}>
              Done
            </button>
          </div>
        </Dialog>
        {installing && <InstallKeyDialog sshKey={created} onClose={() => setInstalling(false)} />}
      </>
    );
  }

  return (
    <Dialog title="Generate key" onClose={busy ? undefined : onClose}>
      <form className="form" onSubmit={(e) => void submit(e)}>
        <div className="dialog-content">
          <div className="field">
            <label htmlFor={algoId}>Algorithm</label>
            <select
              id={algoId}
              value={algo}
              onChange={(e) => {
                if (isKeyAlgo(e.target.value)) setAlgo(e.target.value);
              }}
            >
              {ALGORITHMS.map((a) => (
                <option key={a.value} value={a.value}>
                  {a.label}
                </option>
              ))}
            </select>
            {WARNINGS[algo] && (
              <p className="warning small" data-testid="algo-warning">
                {WARNINGS[algo]}
              </p>
            )}
          </div>
          <label className="field">
            <span>Label</span>
            <input value={label} onChange={(e) => setLabel(e.target.value)} autoFocus />
          </label>
          <label className="field">
            <span>Passphrase (optional)</span>
            <input name="passphrase" type="password" autoComplete="new-password" />
          </label>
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
          <button type="submit" className="primary" disabled={busy}>
            {busy ? "Generating…" : "Generate"}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
