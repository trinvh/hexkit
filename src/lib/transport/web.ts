import type { ToolError } from "../ipc";

/** Message posted by the worker for each request (see worker.ts). */
export type WorkerReply =
  | { id: number; ok: true; value: unknown }
  | { id: number; ok: false; error: ToolError };

export interface WorkerRequest {
  id: number;
  action: string;
  params: Record<string, unknown>;
}

interface Pending {
  resolve: (value: unknown) => void;
  reject: (error: ToolError) => void;
}

/**
 * Main-thread side of the web transport. The wasm runs in a Web Worker so slow
 * actions (argon2, bcrypt, RSA key generation) never freeze the page. The
 * worker starts on the first call; if it crashes, pending calls are rejected
 * and the next call starts a fresh one.
 */
export function createWorkerClient(spawn: () => Worker) {
  const pending = new Map<number, Pending>();
  let worker: Worker | undefined;
  let nextId = 0;

  function start(): Worker {
    const w = spawn();
    w.onmessage = (event: MessageEvent<WorkerReply>) => {
      const reply = event.data;
      const call = pending.get(reply.id);
      if (!call) return;
      pending.delete(reply.id);
      if (reply.ok) call.resolve(reply.value);
      else call.reject(reply.error);
    };
    w.onerror = (event: ErrorEvent) => {
      w.terminate();
      worker = undefined;
      const error: ToolError = {
        kind: "other",
        message: `The tool engine stopped: ${event.message || "unknown error"}`,
      };
      for (const call of pending.values()) call.reject(error);
      pending.clear();
    };
    return w;
  }

  return function run<TResult>(
    action: string,
    params: Record<string, unknown>,
  ): Promise<TResult> {
    worker ??= start();
    const id = ++nextId;
    const request: WorkerRequest = { id, action, params };
    const result = new Promise<TResult>((resolve, reject) => {
      pending.set(id, { resolve: resolve as (value: unknown) => void, reject });
    });
    worker.postMessage(request);
    return result;
  };
}

/** Web build's `runAction` transport (selected by the `@transport` alias). */
export const runTransport = createWorkerClient(
  () => new Worker(new URL("./worker.ts", import.meta.url), { type: "module" }),
);
