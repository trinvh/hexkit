import { describe, it, expect } from "vitest";
import { createWorkerClient } from "./web";

interface Request {
  id: number;
  action: string;
  params: unknown;
}

/** Minimal stand-in for a Worker: records requests, lets the test reply. */
class FakeWorker {
  onmessage: ((event: MessageEvent) => void) | null = null;
  onerror: ((event: ErrorEvent) => void) | null = null;
  requests: Request[] = [];
  terminated = false;
  postMessage(message: Request) {
    this.requests.push(message);
  }
  terminate() {
    this.terminated = true;
  }
  reply(data: unknown) {
    this.onmessage?.({ data } as MessageEvent);
  }
}

function setup() {
  const workers: FakeWorker[] = [];
  const run = createWorkerClient(() => {
    const worker = new FakeWorker();
    workers.push(worker);
    return worker as unknown as Worker;
  });
  return { run, workers };
}

describe("createWorkerClient", () => {
  it("starts the worker lazily, on the first call", () => {
    const { run, workers } = setup();
    expect(workers).toHaveLength(0);
    void run("json.format", { input: "{}" });
    expect(workers).toHaveLength(1);
    expect(workers[0].requests[0]).toMatchObject({ action: "json.format", params: { input: "{}" } });
  });

  it("resolves each call with its own reply, in any order", async () => {
    const { run, workers } = setup();
    const a = run("json.a", {});
    const b = run("json.b", {});
    const [ra, rb] = workers[0].requests;
    workers[0].reply({ id: rb.id, ok: true, value: "B" });
    workers[0].reply({ id: ra.id, ok: true, value: "A" });
    await expect(a).resolves.toBe("A");
    await expect(b).resolves.toBe("B");
  });

  it("rejects with the tool error the worker sends back", async () => {
    const { run, workers } = setup();
    const pending = run("json.format", {});
    const error = { kind: "invalid_input", message: "bad" };
    workers[0].reply({ id: workers[0].requests[0].id, ok: false, error });
    await expect(pending).rejects.toEqual(error);
  });

  it("rejects pending calls and starts a fresh worker after a crash", async () => {
    const { run, workers } = setup();
    const pending = run("json.format", {});
    workers[0].onerror?.({ message: "boom" } as ErrorEvent);
    await expect(pending).rejects.toMatchObject({ kind: "other" });
    expect(workers[0].terminated).toBe(true);

    void run("json.format", {});
    expect(workers).toHaveLength(2);
  });
});
