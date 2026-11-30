import { describe, it, expect } from "vitest";
import { embedSeed, parseWebLaunch } from "./webLaunch";

describe("parseWebLaunch", () => {
  it("reads embed, tool and theme", () => {
    expect(parseWebLaunch("?embed=unix-time&theme=dark")).toEqual({
      embed: "unix-time",
      tool: undefined,
      theme: "dark",
    });
    expect(parseWebLaunch("?tool=credit-card-generator").tool).toBe("credit-card-generator");
  });

  it("ignores unknown tools and themes", () => {
    expect(parseWebLaunch("?embed=nope&tool=nope&theme=sepia")).toEqual({
      embed: undefined,
      tool: undefined,
      theme: undefined,
    });
  });

  it("returns nothing for an empty query", () => {
    expect(parseWebLaunch("")).toEqual({ embed: undefined, tool: undefined, theme: undefined });
  });
});

describe("embedSeed", () => {
  it("starts the embedded timestamp tool at the current Unix time", () => {
    expect(embedSeed("unix-time", Date.UTC(2026, 10, 30, 12, 0, 0, 999))).toBe("1796040000");
  });

  it("leaves other tools empty", () => {
    expect(embedSeed("json-format", Date.now())).toBeUndefined();
  });
});
