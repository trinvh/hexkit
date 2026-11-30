import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

const pkg = JSON.parse(
  readFileSync(new URL("./package.json", import.meta.url), "utf8"),
) as { version: string };

const src = (path: string) =>
  fileURLToPath(new URL(`./src/${path}`, import.meta.url));

// https://vite.dev/config/
// `--mode web` builds the browser version: tool actions run in a wasm worker
// instead of over Tauri IPC (see docs/web-version.md).
export default defineConfig(async ({ mode }) => {
  const web = mode === "web";
  return {
    plugins: [react(), tailwindcss(), ...(web ? [noindex()] : [])],
    define: {
      __APP_VERSION__: JSON.stringify(pkg.version),
      __HEXKIT_WEB__: JSON.stringify(web),
    },
    resolve: {
      alias: {
        "@transport": src(
          web ? "lib/transport/web.ts" : "lib/transport/tauri.ts",
        ),
        "hexkit-wasm/core": src("wasm/core/hexkit_core.js"),
        "hexkit-wasm/full": src("wasm/full/hexkit_full.js"),
      },
    },
    // The wasm worker lazy-loads its modules, which needs ES-module workers.
    worker: { format: "es" as const },
    build: web ? { outDir: "dist-web", target: "es2022" } : undefined,

    // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
    //
    // 1. prevent Vite from obscuring rust errors
    clearScreen: false,
    // 2. tauri expects a fixed port, fail if that port is not available
    server: {
      port: 1420,
      strictPort: true,
      host: host || false,
      hmr: host
        ? {
            protocol: "ws",
            host,
            port: 1421,
          }
        : undefined,
      watch: {
        // 3. tell Vite to ignore watching `src-tauri`
        ignored: ["**/src-tauri/**"],
      },
    },
  };
});

/** The web app duplicates the landing site's tool pages, so keep it out of search. */
function noindex(): Plugin {
  return {
    name: "hexkit-noindex",
    transformIndexHtml: (html) =>
      html.replace(
        '<meta charset="UTF-8" />',
        '<meta charset="UTF-8" />\n    <meta name="robots" content="noindex" />',
      ),
  };
}
