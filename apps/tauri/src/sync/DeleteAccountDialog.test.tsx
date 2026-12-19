import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createMockApi, type MockTetherApi } from "../api/mock";

const backend = vi.hoisted(() => ({ mock: null as unknown as MockTetherApi }));
vi.mock("../api", () => ({
  api: new Proxy({}, { get: (_, key) => Reflect.get(backend.mock, key) }),
}));

import { DeleteAccountDialog } from "./DeleteAccountDialog";

const INVITE = "tether1-invite-demo";

beforeEach(async () => {
  HTMLDialogElement.prototype.showModal = function showModal() {
    this.setAttribute("open", "");
  };
  backend.mock = createMockApi();
  await backend.mock.vaultCreate("pw");
  await backend.mock.sync.enable(INVITE, "alice", "pw", { new: true });
});
afterEach(cleanup);

const confirmBox = () => screen.getByLabelText(/type the account name/i) as HTMLInputElement;
const passwordBox = () => screen.getByLabelText("Master password") as HTMLInputElement;
const deleteButton = () => screen.getByRole("button", { name: "Delete account" }) as HTMLButtonElement;

describe("DeleteAccountDialog", () => {
  it("stays disabled until the account name is typed", () => {
    render(<DeleteAccountDialog username="alice" onClose={() => {}} onDeleted={() => {}} />);
    expect(deleteButton().disabled).toBe(true);
    fireEvent.change(confirmBox(), { target: { value: "alic" } });
    expect(deleteButton().disabled).toBe(true);
    fireEvent.change(confirmBox(), { target: { value: "alice" } });
    expect(deleteButton().disabled).toBe(false);
  });

  it("deletes the account and turns sync off", async () => {
    const onDeleted = vi.fn();
    render(<DeleteAccountDialog username="alice" onClose={() => {}} onDeleted={onDeleted} />);
    fireEvent.change(confirmBox(), { target: { value: "alice" } });
    passwordBox().value = "pw";
    fireEvent.click(deleteButton());
    await waitFor(() => expect(onDeleted).toHaveBeenCalled());
    expect(await backend.mock.sync.status()).toEqual({ account: null, status: { state: "off" } });
  });

  it("keeps sync on and clears the field after a wrong password", async () => {
    const onDeleted = vi.fn();
    render(<DeleteAccountDialog username="alice" onClose={() => {}} onDeleted={onDeleted} />);
    fireEvent.change(confirmBox(), { target: { value: "alice" } });
    passwordBox().value = "nope";
    fireEvent.click(deleteButton());
    await waitFor(() => expect(screen.getByRole("alert")).toBeTruthy());
    expect(onDeleted).not.toHaveBeenCalled();
    expect(passwordBox().value).toBe("");
    expect((await backend.mock.sync.status()).account?.username).toBe("alice");
  });

  it("says to update the server when it is too old", async () => {
    backend.mock.control.failNextSync("deleteAccount", "updateServer", "the sync server is older than this app; update the server");
    render(<DeleteAccountDialog username="alice" onClose={() => {}} onDeleted={() => {}} />);
    fireEvent.change(confirmBox(), { target: { value: "alice" } });
    passwordBox().value = "pw";
    fireEvent.click(deleteButton());
    await waitFor(() => expect(screen.getByText(/update the termlyx server/i)).toBeTruthy());
  });
});
