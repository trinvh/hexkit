import { describe, it, expect, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { useApp } from "../../store/app";

// Render as the browser build.
vi.mock("../../lib/platform", () => ({ IS_WEB: true }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: () => new Promise(() => {}) }));
vi.mock("../ui/CodeEditor", () => ({
  CodeEditor: ({ ariaLabel }: { ariaLabel?: string }) => (
    <div data-testid="code-editor" aria-label={ariaLabel} />
  ),
}));

import { ToolPane } from "../layout/ToolPane";
import { SidebarFooter } from "../layout/SidebarFooter";
import { EmbedShell } from "./EmbedShell";

describe("web build", () => {
  it("shows a desktop download prompt for desktop-only tools", () => {
    useApp.setState({ activeToolId: "http-client" });
    render(<ToolPane />);
    expect(screen.getByText("HTTP Client needs the desktop app")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Download Hexkit for desktop/ })).toBeInTheDocument();
  });

  it("still renders browser-capable tools", async () => {
    useApp.setState({ activeToolId: "json-format" });
    render(<ToolPane />);
    expect(await screen.findByRole("radio", { name: "2 spaces" })).toBeInTheDocument();
  });

  it("replaces the version footer with the offline notice", () => {
    render(<SidebarFooter />);
    expect(screen.getByText(/nothing leaves this device/)).toBeInTheDocument();
    expect(screen.queryByText(/Feedback/)).not.toBeInTheDocument();
  });

  it("embeds a single tool with the offline notice and a link to the full app", async () => {
    render(<EmbedShell toolId="json-format" />);
    expect(await screen.findByRole("radio", { name: "2 spaces" })).toBeInTheDocument();
    expect(screen.getByText(/nothing leaves this device/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /All tools/ })).toHaveAttribute(
      "href",
      `${import.meta.env.BASE_URL}?tool=json-format`,
    );
  });

  it("shows a seeded value in the embedded timestamp tool", async () => {
    useApp.setState({ seed: { value: "1796040000" } });
    render(<EmbedShell toolId="unix-time" />);
    expect(await screen.findByDisplayValue("1796040000")).toBeInTheDocument();
  });
});
