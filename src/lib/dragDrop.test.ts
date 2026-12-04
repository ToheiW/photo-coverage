import { beforeEach, describe, expect, it, vi } from "vitest";

type RawPayload =
  | { type: "enter" }
  | { type: "over" }
  | { type: "leave" }
  | { type: "drop"; paths: string[] };

const mocks = vi.hoisted(() => ({
  callback: null as null | ((event: { payload: RawPayload }) => void),
  unlisten: vi.fn(),
  onDragDropEvent: vi.fn(),
}));

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: (cb: (event: { payload: RawPayload }) => void) => {
      mocks.callback = cb;
      mocks.onDragDropEvent(cb);
      return Promise.resolve(mocks.unlisten);
    },
  }),
}));

import { onFileDrop } from "./dragDrop";

beforeEach(() => {
  vi.clearAllMocks();
  mocks.callback = null;
});

describe("onFileDrop LIFO ownership stack", () => {
  it("routes drops to the topmost handler (open activity overrides global Inbox) and restores global routing on unmount", async () => {
    const globalHandler = vi.fn();
    const activityHandler = vi.fn();

    const stopGlobal = onFileDrop(globalHandler);
    await Promise.resolve();

    mocks.callback?.({ payload: { type: "enter" } });
    expect(globalHandler).toHaveBeenCalledWith("enter", []);

    // Mounting an open activity claims drop ownership and clears global hover state.
    const stopActivity = onFileDrop(activityHandler);
    expect(globalHandler).toHaveBeenLastCalledWith("leave", []);

    mocks.callback?.({ payload: { type: "drop", paths: ["/Desktop/a.jpg"] } });
    expect(activityHandler).toHaveBeenCalledWith("drop", ["/Desktop/a.jpg"]);
    expect(globalHandler).not.toHaveBeenCalledWith("drop", expect.anything());

    // Closing the activity restores global Inbox drop routing.
    stopActivity();
    mocks.callback?.({ payload: { type: "drop", paths: ["/Desktop/b.jpg"] } });
    expect(globalHandler).toHaveBeenCalledWith("drop", ["/Desktop/b.jpg"]);

    // Only one native webview listener was attached and detached once empty.
    expect(mocks.onDragDropEvent).toHaveBeenCalledTimes(1);
    stopGlobal();
    expect(mocks.unlisten).toHaveBeenCalledTimes(1);
  });
});
