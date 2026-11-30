import { describe, it, expect } from "vitest";
import { parseWebLaunch } from "./webLaunch";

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
