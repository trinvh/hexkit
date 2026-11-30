# Hexkit in the browser

Status: implemented on `u/trinvh/hexkit-web` (this repo) and `feat/web-tools`
(landing repo). Not merged or deployed.

## Goal

Search Console shows the `/tools/<slug>` pages on hexkit.apps.trinvh.com getting
impressions (top: unix-timestamp-converter, test-credit-card-generator,
self-signed-certificate-generator, home). Those pages only describe a tool.
Put the working tool on the page, running locally in the browser, and use it to
pull people towards the desktop download.

Constraints: same Rust code as desktop, same React UI, no network calls, no
analytics, desktop build unchanged, existing URLs and SEO copy unchanged.

## Architecture

```
crates/devtools-core   (unchanged logic; new `full` feature, on by default)
        │
        ├── src-tauri / hexkit-cli / hexkit-mcp   → default features (all tools)
        └── crates/hexkit-wasm  (wasm-bindgen)    → two browser modules:
              hexkit_core.wasm   --no-default-features   (~1.0 MB brotli)
              hexkit_full.wasm   --features full         (~2.8 MB brotli)

src/lib/ipc.ts  runAction()  →  "@transport" alias, picked at build time
        ├── desktop (vite default mode): transport/tauri.ts → invoke("run_action")
        └── web     (vite --mode web):   transport/web.ts   → Web Worker → wasm
```

### Rust

- `crates/hexkit-wasm` exposes `run_action(action, paramsJson) -> resultJson`
  and `namespaces() -> json`, wrapping `devtools_core::run`. It's the same
  entry point Tauri's `run_action` command and the CLI use, so inputs, outputs
  and the `{kind, message}` error shape are identical. JSON strings cross the
  boundary, which keeps key order exactly as on desktop (`preserve_order`).
- wasm32 portability lives entirely in `hexkit-wasm/Cargo.toml`, under a
  `cfg(target_arch = "wasm32")` block: getrandom 0.2 `js`, 0.3/0.4 `wasm_js`,
  uuid `js`, jiff `js` (clock + system time zone from `Intl`). jiff bundles
  tzdata on wasm by default. devtools-core itself has no filesystem, threads,
  clipboard or process use.
- One real incompatibility, found in the browser: `pgp` 0.19 read the clock
  through `std::time::SystemTime::now()`, which panics on wasm32, so PGP
  keygen/encrypt/sign crashed. `pgp` 0.21 (latest) has a `wasm` feature that
  switches to `web-time`; the workspace is bumped to 0.21 (one rename in
  `pgp.rs`: `ECCCurve::Curve25519` → `Curve25519Legacy`, same OID, same keys)
  and `hexkit-wasm`'s `full` feature enables `pgp/wasm`. Native builds keep
  `std::time`. The smoke test now runs a full PGP round trip.
- Size: one module with every tool is 10.9 MB / 2.83 MB brotli. lightningcss,
  malva, markup_fmt, minify-html/oxc, html2md/html5ever, image/rqrr/qrcode and
  pgp make up most of it. devtools-core now has a `full` feature that gates the
  six modules using them (`css`, `htmlfmt`, `js`, `htmlmd`, `qr`, `pgp`). It's
  a default feature, so every native consumer still gets every tool.
- `actions.rs` declares the route table once (a small `routes!` macro), which
  generates both `run` and `namespaces()`. The browser asks the core module for
  its namespaces and fetches the full module only for actions it lacks. No JS
  list to keep in sync.
- `[profile.wasm-release]` (opt-level z, LTO, 1 CGU, panic=abort) plus
  `wasm-opt -Oz`. `release` is untouched.

### Frontend

- **Transport** (`src/lib/transport/`): `ipc.ts` imports `runTransport` from
  the `@transport` alias. Vite resolves it to `tauri.ts` by default and to
  `web.ts` under `--mode web` (tsconfig `paths` points at the Tauri one for
  type-checking; both export the same signature). The desktop bundle never
  references wasm.
- **Web transport** runs the wasm in a module Web Worker, so slow actions
  (argon2, bcrypt, RSA-4096 PGP keygen) never freeze the page. `engine.ts`
  holds the pure loading/routing logic (core first, full on demand, reset after
  a panic trap or failed load), unit-tested with fake modules.
- **Platform flag** `IS_WEB` (`src/lib/platform.ts`, compile-time
  `__HEXKIT_WEB__`). On web:
  - not mounted: CLI install manager + badge, update check (manual and
    automatic), MCP settings, native view-menu sync, deep-link listener;
  - the browser context menu isn't suppressed;
  - clipboard already falls back to `navigator.clipboard`, download already
    falls back to an anchor; both work unchanged;
  - a "Runs in your browser · nothing leaves this device · Get the desktop app"
    notice replaces the version/update footer.
- **Desktop-only tools** get `desktopOnly: true` in the registry. On web they
  stay in the sidebar and palette but render a "Desktop app only" panel with
  the reason and a download button. Today that's only **HTTP Client** (it makes
  real network requests through Rust; a browser can't without CORS, and it
  would break the "nothing leaves your machine" promise).
- **Embed mode**: `/app/?embed=<toolId>&theme=dark|light` renders just that
  tool (no sidebar/tabs/palette) plus a one-line footer: offline notice,
  "Open full app", "Download". State isn't persisted in embed mode (the tab
  isn't in the store, so `useToolState` never writes). `/app/?tool=<toolId>`
  opens the full app on that tool.

## Which tools work on web

All 64 registered tools except HTTP Client. Six of them (CSS/HTML/JS
formatters, HTML→Markdown, QR generate/read, the seven PGP tools) load the
full module on first use; everything else uses the core module.

Not available anywhere yet: a **self-signed certificate generator**. The landing
page `/tools/self-signed-certificate-generator` (a top-3 page by impressions)
describes one, but devtools-core only decodes X.509. That page gets no embed
for now and keeps its current copy. Follow-up: add `x509.generate` (rcgen, which
needs `ring` → clang with a wasm32 target for the browser build) and fix the
page copy in the meantime.

## Landing integration (`../hexkit-devutils-landing`)

- The web app is built with `vite build --mode web --base /app/` into
  `dist-web/`. The landing's `make site` builds the landing, builds the app in
  `HEXKIT_DIR` and copies it to `dist/app/`; `make deploy` and `make preview`
  depend on it, so the site can't ship without the app. The Worker's
  static-assets binding serves it; no Worker code changes. With
  `html_handling = "drop-trailing-slash"`, `/app/` redirects (307) to `/app`,
  so the iframe uses `/app?embed=…` directly. `/app/` is `noindex` (it duplicates the tool
  pages) and is not in the sitemap.
- Each landing `Tool` gets an optional `appTool` (registry id). `/tools/<slug>`
  pages with one render the tool right under the H1, above the fold, in an
  `<iframe src="/app?embed=<id>&theme=dark">`:
  - the prerendered HTML contains a fixed-size placeholder (no CLS) with a
    `<noscript>`-safe message and the download link; the iframe `src` is set
    after `window.load` + idle, so the wasm never competes with LCP (the H1
    text);
  - the iframe isolates the app's Tailwind tokens from the landing's;
  - title, meta, canonical, JSON-LD, intro, how-to, FAQ, related links are
    untouched; the screenshot moves below the tool.
- Registry ids become part of the cross-repo contract (like action ids): if a
  tool id is renamed here, update `appTool` in the landing `data.ts`.

## Size budget

| Asset | Budget (brotli) | Loaded |
| --- | --- | --- |
| landing page JS/CSS | unchanged | always |
| web app shell + tool chunk | ≤ 250 KB | after `load`, inside the iframe |
| `hexkit_core.wasm` | ≤ 1.1 MB | on the first tool action |
| `hexkit_full.wasm` | ≤ 3.0 MB | only for the six heavy tools |

All are content-hashed and cacheable forever, so a visitor who opens a second
tool page downloads nothing new.

## Make targets

This repo: `make wasm-tools` (one-time), `make wasm`, `make test-wasm`,
`make web-app` (dev server, wasm transport), `make web-bundle` (→ `dist-web/`),
`make web-preview`.
Landing: `make site` (landing + web app from `HEXKIT_DIR`, default
`../hexkit-devutils`), `make app-bundle`, `make app`, `make preview` (serves
`dist/` through `wrangler dev` so trailing-slash and asset handling match
Cloudflare).

## Verified

- `cargo test --workspace` (454), clippy `-D warnings` on the workspace and on
  `hexkit-wasm` for wasm32 (core and full), vitest (418 incl. transport,
  launch parsing and web-UI tests), desktop `pnpm build` (contains no wasm or
  worker), `make test-wasm` (7 Node tests on the real modules).
- In Chrome, through `wrangler dev`: `/tools/unix-timestamp-converter`,
  `/tools/test-credit-card-generator`, `/tools/x509-certificate-decoder` with
  the tool working in the embed; `/app` full app; PGP keygen after the fix.
  Locally measured: CLS 0, LCP = description text, the iframe request starts
  after `load`.
- Prerendered HTML (no JS) still has title, canonical, JSON-LD, H1, intro,
  how-to and FAQ; the embed placeholder includes a `<noscript>` message.

## Not done / follow-ups

- Phone-width layout not verified (the app UI is desktop-first; the embed is a
  fixed 600 px box with internal scroll).
- The embedded timestamp tool starts empty; seeding "now" for embeds would show
  value immediately.
- Lighthouse on the deployed site (local numbers aren't representative of
  real network conditions for the 1 MB core wasm).

- Self-signed certificate generator (see above).
- Further core-module trimming (jiff tzdata + regex Unicode tables are most of
  the remaining `.rodata`).
- Raycast extension: no changes; the web app adds no action ids.
