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
});
