import { describe, it, expect, vi } from "vitest";
import { createEngine, type WasmModule } from "./engine";

function fakeModule(
  namespaces: string[],
  run: (action: string, params: unknown) => unknown = (action) => ({ ran: action }),
): WasmModule {
  return {
    namespaces: () => JSON.stringify(namespaces),
    run_action: (action, paramsJson) => JSON.stringify(run(action, JSON.parse(paramsJson))),
  };
}

describe("createEngine", () => {
  it("runs core actions without loading the full module", async () => {
    const loadFull = vi.fn();
    const engine = createEngine(async () => fakeModule(["json", "time"]), loadFull);

    await expect(engine("json.format", { input: "{}" })).resolves.toEqual({ ran: "json.format" });
    expect(loadFull).not.toHaveBeenCalled();
  });

  it("passes params through as JSON", async () => {
    const seen: unknown[] = [];
    const engine = createEngine(
      async () => fakeModule(["json"], (_a, params) => (seen.push(params), "ok")),
      vi.fn(),
    );
    await engine("json.format", { input: "{}", indent: "  " });
    expect(seen).toEqual([{ input: "{}", indent: "  " }]);
  });

  it("loads the full module once, only for namespaces core lacks", async () => {
    const loadFull = vi.fn(async () => fakeModule(["json", "pgp"]));
    const engine = createEngine(async () => fakeModule(["json"]), loadFull);

    await expect(engine("pgp.keygen", {})).resolves.toEqual({ ran: "pgp.keygen" });
    await engine("pgp.sign", {});
    expect(loadFull).toHaveBeenCalledTimes(1);
  });

  it("loads the core module once across calls", async () => {
    const loadCore = vi.fn(async () => fakeModule(["json"]));
    const engine = createEngine(loadCore, vi.fn());
    await Promise.all([engine("json.a", {}), engine("json.b", {})]);
    expect(loadCore).toHaveBeenCalledTimes(1);
  });

  it("rethrows tool errors as {kind, message}", async () => {
    const engine = createEngine(
      async () => ({
        namespaces: () => '["json"]',
        run_action: () => {
          throw '{"kind":"invalid_input","message":"bad json"}';
        },
      }),
      vi.fn(),
    );
    await expect(engine("json.format", {})).rejects.toEqual({
      kind: "invalid_input",
      message: "bad json",
    });
  });

  it("reloads a module after a panic trap and reports an error", async () => {
    let calls = 0;
    const loadCore = vi.fn(async () =>
      fakeModule(["json"], () => {
        calls += 1;
        if (calls === 1) throw new WebAssembly.RuntimeError("unreachable");
        return "recovered";
      }),
    );
    const engine = createEngine(loadCore, vi.fn());

    await expect(engine("json.format", {})).rejects.toMatchObject({ kind: "other" });
    await expect(engine("json.format", {})).resolves.toBe("recovered");
    expect(loadCore).toHaveBeenCalledTimes(2);
  });

  it("retries loading after a failed load", async () => {
    const loadCore = vi
      .fn<() => Promise<WasmModule>>()
      .mockRejectedValueOnce(new Error("offline"))
      .mockResolvedValue(fakeModule(["json"]));
    const engine = createEngine(loadCore, vi.fn());

    await expect(engine("json.format", {})).rejects.toMatchObject({
      kind: "other",
      message: expect.stringContaining("offline"),
    });
    await expect(engine("json.format", {})).resolves.toEqual({ ran: "json.format" });
  });
});
