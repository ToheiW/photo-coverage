import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import Toast from "./Toast.svelte";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Toast", () => {
  it("renders nothing when empty and auto-dismisses after 6 seconds", async () => {
    vi.useFakeTimers();
    const onaction = vi.fn();
    const ondismiss = vi.fn();

    const { rerender } = render(Toast, {
      props: {
        message: "",
        actionLabel: "Open",
        onaction,
        ondismiss,
      },
    });

    expect(screen.queryByRole("status")).toBeNull();
    await vi.advanceTimersByTimeAsync(6000);
    expect(ondismiss).not.toHaveBeenCalled();

    await rerender({
      message: "Last opened: Sports Day · Nov 12, 2026",
      actionLabel: "Open",
      onaction,
      ondismiss,
    });

    const toast = screen.getByRole("status");
    expect(toast.textContent).toContain("Last opened: Sports Day · Nov 12, 2026");
    expect(screen.getByRole("button", { name: "Open" })).toBeTruthy();

    await vi.advanceTimersByTimeAsync(5999);
    expect(ondismiss).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(1);
    expect(ondismiss).toHaveBeenCalledTimes(1);
  });

  it("can be dismissed early via the close button and cancels the pending timer", async () => {
    vi.useFakeTimers();
    const onaction = vi.fn();
    const ondismiss = vi.fn();

    const { rerender } = render(Toast, {
      props: {
        message: "Last opened: Sports Day · Nov 12, 2026",
        actionLabel: "Open",
        onaction,
        ondismiss,
      },
    });

    const closeButton = screen.getByRole("button", { name: "Dismiss" });
    await fireEvent.click(closeButton);
    expect(ondismiss).toHaveBeenCalledTimes(1);

    await rerender({
      message: "",
      actionLabel: "Open",
      onaction,
      ondismiss,
    });
    expect(screen.queryByRole("status")).toBeNull();

    await vi.advanceTimersByTimeAsync(6000);
    expect(ondismiss).toHaveBeenCalledTimes(1);
  });

  it("calls onaction when the action button is clicked", async () => {
    const onaction = vi.fn();
    const ondismiss = vi.fn();

    render(Toast, {
      props: {
        message: "Last opened: Sports Day · Nov 12, 2026",
        actionLabel: "Open",
        onaction,
        ondismiss,
      },
    });

    await fireEvent.click(screen.getByRole("button", { name: "Open" }));
    expect(onaction).toHaveBeenCalledTimes(1);
    expect(ondismiss).not.toHaveBeenCalled();
  });

  it("cleans up its timer on unmount", async () => {
    vi.useFakeTimers();
    const onaction = vi.fn();
    const ondismiss = vi.fn();

    const { unmount } = render(Toast, {
      props: {
        message: "Last opened: Sports Day · Nov 12, 2026",
        actionLabel: "Open",
        onaction,
        ondismiss,
      },
    });

    unmount();
    await vi.advanceTimersByTimeAsync(6000);
    expect(ondismiss).not.toHaveBeenCalled();
  });

  it("renders without an action button when actionLabel and onaction are omitted", () => {
    const ondismiss = vi.fn();

    render(Toast, {
      props: {
        message: "3 already in Vault",
        ondismiss,
      },
    });

    const toast = screen.getByRole("status");
    expect(toast.textContent).toContain("3 already in Vault");
    expect(screen.getAllByRole("button")).toHaveLength(1);
    expect(screen.getByRole("button", { name: "Dismiss" })).toBeTruthy();
  });

  it("stays sticky when duration is 0", async () => {
    vi.useFakeTimers();
    const ondismiss = vi.fn();

    render(Toast, {
      props: {
        message: "Added 2 photos",
        actionLabel: "Move originals to Trash",
        onaction: vi.fn(),
        ondismiss,
        duration: 0,
      },
    });

    await vi.advanceTimersByTimeAsync(60000);
    expect(ondismiss).not.toHaveBeenCalled();
  });

  it("pauses auto-dismiss while hovered, focused, or actionDisabled", async () => {
    vi.useFakeTimers();
    const ondismiss = vi.fn();

    const { rerender } = render(Toast, {
      props: {
        message: "Added 2 photos",
        actionLabel: "Open",
        actionDisabled: false,
        onaction: vi.fn(),
        ondismiss,
        duration: 6000,
      },
    });

    const toast = screen.getByRole("status");
    await vi.advanceTimersByTimeAsync(2000);
    await fireEvent.pointerEnter(toast);
    await vi.advanceTimersByTimeAsync(10000);
    expect(ondismiss).not.toHaveBeenCalled();

    await fireEvent.pointerLeave(toast);
    await vi.advanceTimersByTimeAsync(3999);
    expect(ondismiss).not.toHaveBeenCalled();

    await rerender({
      message: "Added 2 photos",
      actionLabel: "Open",
      actionDisabled: true,
      onaction: vi.fn(),
      ondismiss,
      duration: 6000,
    });
    await vi.advanceTimersByTimeAsync(5000);
    expect(ondismiss).not.toHaveBeenCalled();

    await rerender({
      message: "Added 2 photos",
      actionLabel: "Open",
      actionDisabled: false,
      onaction: vi.fn(),
      ondismiss,
      duration: 6000,
    });
    await vi.advanceTimersByTimeAsync(1);
    expect(ondismiss).toHaveBeenCalledTimes(1);
  });

  it("sets --toast-offset without overwriting --toast-bottom when bottomOffset is provided", () => {
    render(Toast, {
      props: {
        message: "Updated count",
        ondismiss: vi.fn(),
        bottomOffset: "calc(var(--toast-bottom, 1.4rem) + 3.6rem)",
      },
    });

    const toast = screen.getByRole("status");
    expect(toast.style.getPropertyValue("--toast-offset")).toBe(
      "calc(var(--toast-bottom, 1.4rem) + 3.6rem)",
    );
    expect(toast.style.getPropertyValue("--toast-bottom")).toBe("");
  });
});
