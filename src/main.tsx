import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "@fontsource-variable/space-grotesk";
import "@fontsource-variable/jetbrains-mono";
import "./styles/globals.css";
import { IS_WEB } from "./lib/platform";
import { embedSeed, parseWebLaunch } from "./lib/webLaunch";
import { useTheme } from "./lib/theme";
import { useApp } from "./store/app";
import { EmbedShell } from "./components/web/EmbedShell";

const launch = IS_WEB ? parseWebLaunch(window.location.search) : {};

if (!IS_WEB) {
  // Suppress the WebView's default right-click context menu so the app feels
  // native. The custom <Menu> primitive in the sidebar/topbar still works
  // because it's driven by React onContextMenu handlers — preventDefault stops
  // only the browser's built-in menu, not React's synthetic dispatch. In a
  // real browser people expect their own menu, so leave it alone there.
  window.addEventListener("contextmenu", (e) => e.preventDefault());
}
if (launch.theme) useTheme.getState().setUnsaved(launch.theme);
if (launch.tool) useApp.getState().setActiveTool(launch.tool);
if (launch.embed) {
  const value = embedSeed(launch.embed, Date.now());
  if (value !== undefined) useApp.setState({ seed: { value } });
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {launch.embed ? <EmbedShell toolId={launch.embed} /> : <App />}
  </React.StrictMode>,
);
