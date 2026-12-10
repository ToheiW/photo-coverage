import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import StatusNotice from "./StatusNotice.svelte";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("StatusNotice", () => {
  it("auto-dismisses after 5 seconds", async () => {
    vi.useFakeTimers();
    const ondismiss = vi.fn();

    render(StatusNotice, {
      props: {
        message: "Backup saved (42 KB).",
        ondismiss,
      },
    });

    const notice = screen.getByRole("status");
    expect(notice.textContent).toContain("Backup saved (42 KB).");

    await vi.advanceTimersByTimeAsync(4999);
    expect(ondismiss).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(1);
    expect(ondismiss).toHaveBeenCalledTimes(1);
  });

  it("can be dismissed early via the close button and cancels the pending timer", async () => {
    vi.useFakeTimers();
    const ondismiss = vi.fn();

    const { rerender } = render(StatusNotice, {
      props: {
        message: "Exported coverage for 12 students.",
        ondismiss,
      },
    });

    const closeButton = screen.getByRole("button", { name: "Dismiss notice" });
    await fireEvent.click(closeButton);
    expect(ondismiss).toHaveBeenCalledTimes(1);

    await rerender({ message: "", ondismiss });
    expect(screen.queryByRole("status")).toBeNull();

    await vi.advanceTimersByTimeAsync(5000);
    expect(ondismiss).toHaveBeenCalledTimes(1);
  });

  it("resets its auto-dismiss timer when replaced by a new message", async () => {
    vi.useFakeTimers();
    const ondismiss = vi.fn();

    const { rerender } = render(StatusNotice, {
      props: {
        message: "Raised 2 counts from tagged photos.",
        ondismiss,
      },
    });

    await vi.advanceTimersByTimeAsync(3500);
    expect(ondismiss).not.toHaveBeenCalled();

    await rerender({
      message: "All counts already match or exceed the tagged photos.",
      ondismiss,
    });

    await vi.advanceTimersByTimeAsync(4999);
    expect(ondismiss).not.toHaveBeenCalled();
    expect(screen.getByRole("status").textContent).toContain(
      "All counts already match or exceed the tagged photos.",
    );

    await vi.advanceTimersByTimeAsync(1);
    expect(ondismiss).toHaveBeenCalledTimes(1);
  });

  it("renders nothing when empty and cleans up timers on unmount", async () => {
    vi.useFakeTimers();
    const ondismiss = vi.fn();

    const { rerender, unmount } = render(StatusNotice, {
      props: {
        message: "",
        ondismiss,
      },
    });

    expect(screen.queryByRole("status")).toBeNull();
    await vi.advanceTimersByTimeAsync(5000);
    expect(ondismiss).not.toHaveBeenCalled();

    await rerender({ message: "Backup saved (10 KB).", ondismiss });
    unmount();

    await vi.advanceTimersByTimeAsync(5000);
    expect(ondismiss).not.toHaveBeenCalled();
  });

  it("stays sticky when duration is 0 and pauses auto-dismiss on hover or focus", async () => {
    vi.useFakeTimers();
    const ondismiss = vi.fn();

    const { rerender } = render(StatusNotice, {
      props: {
        message: "Important notice",
        ondismiss,
        duration: 0,
      },
    });

    await vi.advanceTimersByTimeAsync(30000);
    expect(ondismiss).not.toHaveBeenCalled();

    await rerender({
      message: "Timed notice",
      ondismiss,
      duration: 5000,
    });

    const notice = screen.getByRole("status");
    await vi.advanceTimersByTimeAsync(2000);
    await fireEvent.focusIn(notice);
    await vi.advanceTimersByTimeAsync(10000);
    expect(ondismiss).not.toHaveBeenCalled();

    await fireEvent.focusOut(notice, { relatedTarget: document.body });
    await vi.advanceTimersByTimeAsync(2999);
    expect(ondismiss).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(1);
    expect(ondismiss).toHaveBeenCalledTimes(1);
  });
});
