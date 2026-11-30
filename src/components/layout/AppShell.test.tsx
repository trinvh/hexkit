import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useApp } from "../../store/app";

vi.mock("../ui/CodeEditor", () => ({
  CodeEditor: () => <div data-testid="code-editor" />,
}));

import { AppShell } from "./AppShell";

describe("AppShell", () => {
  beforeEach(() => {
    useApp.setState({ activeToolId: "json-format", paletteOpen: false });
  });

  it("composes the brand, sidebar, and active tool", () => {
    render(<AppShell />);
    expect(screen.getByText("Hexkit")).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: "JSON Format / Validate" }),
    ).toBeInTheDocument();
  });

  it("opens the tool list as a drawer on small screens and closes it after picking a tool", async () => {
    const user = userEvent.setup();
    render(<AppShell />);
    expect(screen.queryByRole("dialog", { name: "Tools" })).toBeNull();

    await user.click(screen.getByRole("button", { name: "Open tools menu" }));
    const drawer = screen.getByRole("dialog", { name: "Tools" });
    await user.click(within(drawer).getByRole("button", { name: /SQL Formatter/ }));

    expect(screen.queryByRole("dialog", { name: "Tools" })).toBeNull();
    expect(useApp.getState().activeToolId).toBe("sql-formatter");
  });

  it("closes the drawer with Escape or the backdrop", async () => {
    const user = userEvent.setup();
    render(<AppShell />);

    await user.click(screen.getByRole("button", { name: "Open tools menu" }));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Tools" })).toBeNull();

    await user.click(screen.getByRole("button", { name: "Open tools menu" }));
    await user.click(screen.getByRole("button", { name: "Close tools menu" }));
    expect(screen.queryByRole("dialog", { name: "Tools" })).toBeNull();
  });
});
