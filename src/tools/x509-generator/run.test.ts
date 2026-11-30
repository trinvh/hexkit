import { describe, it, expect, vi, beforeEach } from "vitest";

const x509Generate = vi.fn();
vi.mock("./api", () => ({
  x509Generate: (...args: unknown[]) => x509Generate(...args),
}));

import { parseSans, runGenerate } from "./run";

describe("parseSans", () => {
  it("splits on newlines, commas and spaces and drops blanks", () => {
    expect(parseSans("localhost, 127.0.0.1\n\n  *.dev.test ::1 ")).toEqual([
      "localhost",
      "127.0.0.1",
      "*.dev.test",
      "::1",
    ]);
  });

  it("returns an empty list for blank input", () => {
    expect(parseSans("  \n ")).toEqual([]);
  });
});

describe("runGenerate", () => {
  beforeEach(() => x509Generate.mockReset());

  const form = {
    commonName: "localhost",
    sans: "localhost\n127.0.0.1",
    organization: "Hexkit",
    days: "30",
    keyType: "ecdsa-p256" as const,
    isCa: false,
  };

  it("returns null when there is no name at all", () => {
    expect(runGenerate({ ...form, commonName: " ", sans: "" })).toBeNull();
    expect(x509Generate).not.toHaveBeenCalled();
  });

  it("sends the backend params with parsed SANs and numeric days", () => {
    x509Generate.mockReturnValue(Promise.resolve({}));
    runGenerate(form);
    expect(x509Generate).toHaveBeenCalledWith({
      common_name: "localhost",
      sans: ["localhost", "127.0.0.1"],
      organization: "Hexkit",
      days: 30,
      key: "ecdsa-p256",
      is_ca: false,
    });
  });

  it("passes non-numeric days through as 0 so the backend reports it", () => {
    x509Generate.mockReturnValue(Promise.resolve({}));
    runGenerate({ ...form, days: "abc" });
    expect(x509Generate.mock.calls[0][0].days).toBe(0);
  });
});
