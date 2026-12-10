import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import ModalFixture from "./Modal.test.svelte";

afterEach(() => {
  cleanup();
});

describe("Modal", () => {
  it("hides the close button and ignores backdrop clicks and Escape when dismissible is false", async () => {
    const onclose = vi.fn();
    render(ModalFixture, { dismissible: false, onclose });

    expect(screen.getByRole("dialog", { name: "Test dialog" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Close" })).toBeNull();

    const backdrop = screen.getByRole("presentation");
    await fireEvent.click(backdrop);
    expect(onclose).not.toHaveBeenCalled();

    await fireEvent.keyDown(window, { key: "Escape" });
    expect(onclose).not.toHaveBeenCalled();
  });

  it("shows the close button and dismisses on close click, backdrop click, and Escape by default", async () => {
    const onclose = vi.fn();
    render(ModalFixture, { onclose });

    const closeButton = screen.getByRole("button", { name: "Close" });
    await fireEvent.click(closeButton);
    expect(onclose).toHaveBeenCalledTimes(1);

    const backdrop = screen.getByRole("presentation");
    await fireEvent.click(backdrop);
    expect(onclose).toHaveBeenCalledTimes(2);

    await fireEvent.keyDown(window, { key: "Escape" });
    expect(onclose).toHaveBeenCalledTimes(3);
  });

  it("moves focus to the first focusable input or control inside the dialog on open", () => {
    render(ModalFixture, { onclose: vi.fn() });

    const input = screen.getByPlaceholderText("Semester name");
    expect(document.activeElement).toBe(input);
  });

  it("falls back to focusing the dialog container when no focusable controls exist", () => {
    render(ModalFixture, {
      dismissible: false,
      hasControls: false,
      onclose: vi.fn(),
    });

    const dialog = screen.getByRole("dialog", { name: "Test dialog" });
    expect(document.activeElement).toBe(dialog);
  });

  it("wraps Tab and Shift+Tab within the dialog", async () => {
    render(ModalFixture, { onclose: vi.fn() });

    const closeButton = screen.getByRole("button", { name: "Close" });
    const saveButton = screen.getByRole("button", { name: "Save" });

    saveButton.focus();
    await fireEvent.keyDown(window, { key: "Tab" });
    expect(document.activeElement).toBe(closeButton);

    await fireEvent.keyDown(window, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(saveButton);
  });

  it("keeps focus on the dialog container on Tab when there are no focusable controls", async () => {
    render(ModalFixture, {
      dismissible: false,
      hasControls: false,
      onclose: vi.fn(),
    });

    const dialog = screen.getByRole("dialog", { name: "Test dialog" });
    expect(document.activeElement).toBe(dialog);

    const event = new KeyboardEvent("keydown", {
      key: "Tab",
      cancelable: true,
      bubbles: true,
    });
    window.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(dialog);
  });

  it("restores focus to the previously focused element when closed", async () => {
    render(ModalFixture, { initialOpen: false });

    const trigger = screen.getByRole("button", { name: "Open modal" });
    trigger.focus();
    expect(document.activeElement).toBe(trigger);

    await fireEvent.click(trigger);
    expect(document.activeElement).toBe(
      screen.getByPlaceholderText("Semester name"),
    );

    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(trigger);
  });

  it("wires aria-labelledby to the dialog heading and marks background siblings inert while open", async () => {
    const { container } = render(ModalFixture, { initialOpen: false });
    const trigger = screen.getByRole("button", { name: "Open modal" });

    expect(container.hasAttribute("inert")).toBe(false);

    await fireEvent.click(trigger);
    const dialog = screen.getByRole("dialog", { name: "Test dialog" });
    const heading = screen.getByRole("heading", { name: "Test dialog" });
    expect(dialog.getAttribute("aria-labelledby")).toBe(heading.id);
    expect(container.hasAttribute("inert")).toBe(true);

    await fireEvent.keyDown(window, { key: "Escape" });
    expect(container.hasAttribute("inert")).toBe(false);
  });

  it("does not dismiss when a pointer drag starts inside the sheet and releases on the backdrop", async () => {
    const onclose = vi.fn();
    render(ModalFixture, { onclose });

    const input = screen.getByPlaceholderText("Semester name");
    const backdrop = screen.getByRole("presentation");

    await fireEvent.pointerDown(input);
    await fireEvent.click(backdrop);

    expect(onclose).not.toHaveBeenCalled();

    // A subsequent click starting on the backdrop still dismisses.
    await fireEvent.pointerDown(backdrop);
    await fireEvent.click(backdrop);
    expect(onclose).toHaveBeenCalledTimes(1);
  });
});
