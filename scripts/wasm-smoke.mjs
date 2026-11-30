// Smoke test for the browser modules built by `make wasm`: loads the real
// .wasm files in Node and runs a few actions through the same entry point the
// web app's worker uses. Run with `make test-wasm`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const root = new URL("../", import.meta.url);

async function load(name) {
  const module = await import(new URL(`src/wasm/${name}/hexkit_${name}.js`, root));
  module.initSync({
    module: readFileSync(new URL(`src/wasm/${name}/hexkit_${name}_bg.wasm`, root)),
  });
  return {
    namespaces: () => JSON.parse(module.namespaces()),
    run: (action, params) => JSON.parse(module.run_action(action, JSON.stringify(params))),
    runError: (action, params) => {
      try {
        module.run_action(action, JSON.stringify(params));
      } catch (error) {
        return JSON.parse(error);
      }
      assert.fail(`${action} should have failed`);
    },
  };
}

const core = await load("core");
const full = await load("full");

test("core module leaves the heavy tools to the full module", () => {
  const coreList = core.namespaces();
  const fullList = full.namespaces();
  assert.ok(coreList.includes("time"));
  assert.ok(!coreList.includes("pgp"));
  assert.ok(fullList.includes("pgp"));
  for (const ns of coreList) assert.ok(fullList.includes(ns), `full lacks ${ns}`);
});

test("time.convert reads the clock and converts to a named zone", () => {
  const out = core.run("time.convert", {
    input: "1700000000",
    unit: "auto",
    timezone: "Asia/Ho_Chi_Minh",
  });
  assert.equal(out.epoch_seconds, "1700000000");
  assert.equal(out.iso8601, "2023-11-14T22:13:20Z");
  assert.equal(out.zoned, "2023-11-15 05:13:20 +07");
  assert.match(out.relative, /ago$/);
});

test("card.generate returns Luhn-valid numbers (uses the JS RNG)", () => {
  const cards = core.run("card.generate", { brand: "visa", count: 5 });
  assert.equal(cards.length, 5);
  for (const card of cards) {
    assert.match(card.number, /^4\d{15}$/);
    assert.equal(core.run("luhn.check", { input: card.number }).valid, true);
  }
});

test("x509.decode parses the sample certificate the UI ships", () => {
  const source = readFileSync(new URL("src/tools/x509/X509Tool.tsx", root), "utf8");
  const pem = source.match(/-----BEGIN CERTIFICATE-----[\s\S]+?-----END CERTIFICATE-----/)[0];
  const info = core.run("x509.decode", { input: pem });
  assert.match(info.subject, /hexkit\.app/);
  assert.ok(info.not_after);
});

test("x509.generate makes a self-signed cert the decoder reads back", () => {
  for (const key of ["ecdsa-p256", "ed25519", "rsa-2048"]) {
    const out = core.run("x509.generate", { common_name: "localhost", sans: ["127.0.0.1"], key });
    assert.match(out.private_key, /^-----BEGIN PRIVATE KEY-----/);
    const info = core.run("x509.decode", { input: out.certificate });
    assert.equal(info.subject, "CN=localhost");
  }
});

test("errors come back as {kind, message}, like Tauri IPC", () => {
  const err = core.runError("json.format", { input: "{bad}", indent: "  " });
  assert.equal(err.kind, "invalid_input");
  assert.equal(typeof err.message, "string");
});

test("full module runs a heavy tool (CSS formatter)", () => {
  const out = full.run("css.beautify", { input: "a{color:red}" });
  assert.match(JSON.stringify(out), /color: red/);
});

test("PGP keygen, encrypt/decrypt and sign/verify work (needs a wasm clock)", () => {
  const keys = full.run("pgp.keygen", { user_id: "Alice <alice@hexkit.app>", passphrase: "" });
  const armored = full.run("pgp.encrypt", { input: "hello", public_key: keys.public_key });
  const decrypted = full.run("pgp.decrypt", { input: armored, private_key: keys.private_key });
  assert.equal(decrypted.plaintext, "hello");

  const signature = full.run("pgp.sign", { input: "hello", private_key: keys.private_key });
  const check = full.run("pgp.verify", { input: "hello", signature, public_key: keys.public_key });
  assert.equal(check.valid, true);
});
