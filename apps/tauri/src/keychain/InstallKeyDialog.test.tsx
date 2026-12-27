import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { createMockApi } from "../api/mock";

vi.mock("../api", () => ({ api: createMockApi() }));

import { api } from "../api";
import type { MockTetherApi } from "../api/mock";
import type { Host, SshKey } from "../api/types";
import { InstallKeyDialog } from "./InstallKeyDialog";

const mock = api as MockTetherApi;
let key: SshKey;
let host: Host;

beforeAll(async () => {
  await mock.vaultCreate("master");
});

beforeEach(async () => {
  // jsdom has no <dialog> showModal
  HTMLDialogElement.prototype.showModal = function showModal() {
    this.setAttribute("open", "");
  };
  key = await mock.keyGenerate("ed25519", "laptop");
  const login = await mock.upsertEntity("identity", { label: "ops", username: "deploy", password: "pw" });
  host = await mock.upsertEntity("host", {
    label: "web",
    address: "192.0.2.10",
    settings: { port: 2200, identityId: login.id },
  });
});
afterEach(async () => {
  cleanup();
  await mock.deleteEntity("host", host.id);
});

const installButton = () => screen.getByRole("button", { name: "Install key" }) as HTMLButtonElement;

async function pickHost() {
  await screen.findByRole("option", { name: "web (192.0.2.10)" });
  fireEvent.change(screen.getByLabelText("Host"), { target: { value: host.id } });
  return screen.findByTestId("install-target");
}

describe("InstallKeyDialog", () => {
  it("names the server and account before anything can be installed", async () => {
    render(<InstallKeyDialog sshKey={key} onClose={() => {}} />);
    expect(installButton().disabled).toBe(true);
    const target = await pickHost();
    expect(target.textContent).toContain("192.0.2.10, port 2200");
    expect(target.textContent).toContain("deploy");
    expect(target.textContent).toContain("laptop");
    expect(mock.control.installedKeys().some((l) => l.includes(key.publicOpenssh))).toBe(false);

    fireEvent.click(installButton());
    expect((await screen.findByRole("status")).textContent).toBe(
      "laptop is now installed for deploy@192.0.2.10.",
    );
    expect(screen.getByText(/test sign-in with it worked/)).toBeTruthy();
    expect(mock.control.installedKeys()).toContain(`deploy@192.0.2.10:2200 ${key.publicOpenssh}`);
  });

  it("says so when the key was there already", async () => {
    await mock.keyInstall(key.id, await mock.keyInstallTarget(key.id, host.id));
    render(<InstallKeyDialog sshKey={key} onClose={() => {}} />);
    await pickHost();
    fireEvent.click(installButton());
    expect((await screen.findByRole("status")).textContent).toContain("already installed");
  });

  it("reports a key the server does not accept", async () => {
    mock.control.setKeyInstall({ signIn: "refused" });
    render(<InstallKeyDialog sshKey={key} onClose={() => {}} />);
    await pickHost();
    fireEvent.click(installButton());
    expect(await screen.findByText(/did not accept a sign-in with only this key/)).toBeTruthy();
  });

  it("shows a failure and lets the user try again", async () => {
    mock.control.setKeyInstall({ fail: { code: "keyInstall", message: "The server did not run it." } });
    render(<InstallKeyDialog sshKey={key} onClose={() => {}} />);
    await pickHost();
    fireEvent.click(installButton());
    expect((await screen.findByRole("alert")).textContent).toBe("The server did not run it.");
    await vi.waitFor(() => expect(installButton().disabled).toBe(false));
  });

  it("refuses a host that changed after it was shown, and shows the new account", async () => {
    render(<InstallKeyDialog sshKey={key} onClose={() => {}} />);
    await pickHost();
    await mock.upsertEntity("host", { ...host, address: "192.0.2.99" });
    fireEvent.click(installButton());
    expect((await screen.findByRole("alert")).textContent).toContain("just changed");
    await vi.waitFor(() =>
      expect(screen.getByTestId("install-target").textContent).toContain("192.0.2.99"),
    );
    expect(mock.control.installedKeys().some((l) => l.includes(key.publicOpenssh))).toBe(false);
  });

  it("does not offer a host whose login is this key", async () => {
    const own = await mock.upsertEntity("identity", { label: "key login", username: "root", keyId: key.id });
    await mock.upsertEntity("host", { ...host, settings: { ...host.settings, identityId: own.id } });
    render(<InstallKeyDialog sshKey={key} onClose={() => {}} />);
    await pickHost();
    expect(screen.getByText(/already signs in with this key/)).toBeTruthy();
    expect(installButton().disabled).toBe(true);
  });
});
