import { fireEvent, render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { CodeEditor } from "./CodeEditor";

describe("CodeEditor search", () => {
  it("opens a find-only panel with Mod+F on a read-only (output) editor", () => {
    const { container } = render(<CodeEditor value="hello world" readOnly />);
    const content = container.querySelector(".cm-content") as HTMLElement;

    // Must stay focusable, otherwise the Cmd+F keystroke never reaches CodeMirror.
    expect(content.getAttribute("contenteditable")).toBe("true");

    // jsdom isn't macOS, so CodeMirror's "Mod" resolves to Ctrl here.
    fireEvent.keyDown(content, { key: "f", code: "KeyF", keyCode: 70, ctrlKey: true });

    const panel = container.querySelector(".cm-search");
    expect(panel).not.toBeNull();
    expect(panel?.querySelector("[name=replace]")).toBeNull();
  });

  it("does not let a read-only editor be edited", () => {
    const { container } = render(<CodeEditor value="hello" readOnly />);
    const content = container.querySelector(".cm-content") as HTMLElement;
    expect(content.getAttribute("aria-readonly")).toBe("true");
  });
});
