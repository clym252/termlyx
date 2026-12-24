import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createMockApi } from "../api/mock";

vi.mock("../api", () => ({ api: createMockApi() }));

import { GenerateKeyDialog } from "./GenerateKeyDialog";

beforeEach(() => {
  // jsdom has no <dialog> showModal
  HTMLDialogElement.prototype.showModal = function showModal() {
    this.setAttribute("open", "");
  };
});
afterEach(() => cleanup());

describe("GenerateKeyDialog algorithm warnings", () => {
  it("defaults to Ed25519 with no warning", () => {
    render(<GenerateKeyDialog onClose={() => {}} onGenerated={() => {}} />);
    expect(screen.getByLabelText("Algorithm")).toHaveProperty("value", "ed25519");
    expect(screen.queryByTestId("algo-warning")).toBeNull();
  });

  it("warns, without blocking, for P-256 and RSA 2048", () => {
    render(<GenerateKeyDialog onClose={() => {}} onGenerated={() => {}} />);
    const select = screen.getByLabelText("Algorithm");

    fireEvent.change(select, { target: { value: "ecdsaP256" } });
    expect(screen.getByTestId("algo-warning").textContent).toMatch(/P-256/);
    expect(screen.getByRole("button", { name: "Generate" })).toHaveProperty("disabled", false);

    fireEvent.change(select, { target: { value: "rsa2048" } });
    expect(screen.getByTestId("algo-warning").textContent).toMatch(/RSA 2048/);

    for (const ok of ["ed25519", "ecdsaP384", "ecdsaP521", "rsa4096"]) {
      fireEvent.change(select, { target: { value: ok } });
      expect(screen.queryByTestId("algo-warning")).toBeNull();
    }
  });
});
