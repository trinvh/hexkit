import type { ToolError } from "../ipc";

/** The functions each Hexkit wasm module exports (see crates/hexkit-wasm). */
export interface WasmModule {
  run_action(action: string, paramsJson: string): string;
  namespaces(): string;
}

export type ModuleLoader = () => Promise<WasmModule>;

interface Slot {
  get: () => Promise<WasmModule>;
  reset: () => void;
}

/** Lazily loads a module once; a failed load is retried on the next call. */
function lazySlot(load: ModuleLoader): Slot {
  let pending: Promise<WasmModule> | undefined;
  const reset = () => {
    pending = undefined;
  };
  const get = () => {
    pending ??= load().catch((error: unknown) => {
      reset();
      throw toolError(`Couldn't load the tool engine: ${describe(error)}`);
    });
    return pending;
  };
  return { get, reset };
}

/**
 * Create the browser-side action runner. The small core module is loaded on
 * the first call; the full module (heavy formatters, QR, PGP) only when an
 * action's namespace isn't in core. A wasm trap (a Rust panic) leaves the
 * instance unusable, so the module is dropped and reloaded on the next call.
 */
export function createEngine(loadCore: ModuleLoader, loadFull: ModuleLoader) {
  const core = lazySlot(loadCore);
  const full = lazySlot(loadFull);
  let coreNamespaces: Set<string> | undefined;

  async function slotFor(action: string): Promise<Slot> {
    const module = await core.get();
    coreNamespaces ??= new Set(JSON.parse(module.namespaces()) as string[]);
    return coreNamespaces.has(action.split(".")[0]) ? core : full;
  }

  return async function run(action: string, params: unknown): Promise<unknown> {
    const slot = await slotFor(action);
    const module = await slot.get();
    try {
      return JSON.parse(module.run_action(action, JSON.stringify(params)));
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) {
        slot.reset();
        throw toolError("The tool crashed on this input. Please try again with different input.");
      }
      throw parseToolError(error);
    }
  };
}

function toolError(message: string): ToolError {
  return { kind: "other", message };
}

/** The module throws its `ToolError` as a JSON string. */
function parseToolError(error: unknown): ToolError {
  if (typeof error === "string") {
    try {
      return JSON.parse(error) as ToolError;
    } catch {
      return toolError(error);
    }
  }
  return toolError(describe(error));
}

function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
