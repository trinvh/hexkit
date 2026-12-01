import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";

const invokeSpy = vi.fn();
let invokeImpl: (...args: unknown[]) => Promise<unknown> = () =>
  Promise.resolve(null);
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => {
    invokeSpy(...args);
    return invokeImpl(...args);
  },
}));

import { X509GeneratorTool } from "./X509GeneratorTool";

const generated = {
  certificate:
    "-----BEGIN CERTIFICATE-----\nCERTBODY\n-----END CERTIFICATE-----\n",
  private_key:
    "-----BEGIN PRIVATE KEY-----\nKEYBODY\n-----END PRIVATE KEY-----\n",
  info: {
    subject: "CN=localhost",
    issuer: "CN=localhost",
    serial: "1a:2b",
    not_before: "Nov 30 00:00:00 2026 +00:00",
    not_after: "Dec 30 00:00:00 2026 +00:00",
    signature_algorithm: "1.2.840.10045.4.3.2",
    signature_algorithm_name: "ecdsa-with-SHA256",
    version: "V3",
  },
};

beforeEach(() => {
  invokeSpy.mockReset();
  invokeImpl = () => Promise.resolve(null);
});

describe("X509GeneratorTool", () => {
  it("disables Generate until a name is entered", () => {
    render(<X509GeneratorTool />);
    const button = screen.getByRole("button", { name: /^generate$/i });
    expect(button).toBeDisabled();
    fireEvent.change(screen.getByLabelText("Common name"), {
      target: { value: "localhost" },
    });
    expect(button).not.toBeDisabled();
  });

  it("Sample fills a localhost setup", () => {
    render(<X509GeneratorTool />);
    fireEvent.click(screen.getByRole("button", { name: /sample/i }));
    expect(screen.getByLabelText("Common name")).toHaveValue("localhost");
    expect(screen.getByLabelText("Subject alternative names")).toHaveValue(
      "localhost\n127.0.0.1\n::1",
    );
  });

  it("generates and shows the certificate, key and summary", async () => {
    invokeImpl = () => Promise.resolve(generated);
    render(<X509GeneratorTool />);
    fireEvent.change(screen.getByLabelText("Common name"), {
      target: { value: "localhost" },
    });
    fireEvent.click(screen.getByRole("radio", { name: "Ed25519" }));
    fireEvent.click(screen.getByRole("button", { name: /^generate$/i }));

    expect(await screen.findByText(/CERTBODY/)).toBeInTheDocument();
    expect(screen.getByText(/KEYBODY/)).toBeInTheDocument();
    expect(screen.getByText("Dec 30 00:00:00 2026 +00:00")).toBeInTheDocument();
    expect(invokeSpy).toHaveBeenCalledWith("run_action", {
      action: "x509.generate",
      params: expect.objectContaining({
        common_name: "localhost",
        key: "ed25519",
      }),
    });
  });

  it("shows backend errors", async () => {
    invokeImpl = () =>
      Promise.reject({ kind: "invalid_input", message: "invalid SAN" });
    render(<X509GeneratorTool />);
    fireEvent.change(screen.getByLabelText("Common name"), {
      target: { value: "bad name" },
    });
    fireEvent.click(screen.getByRole("button", { name: /^generate$/i }));
    expect(await screen.findByText("invalid SAN")).toBeInTheDocument();
  });
});
