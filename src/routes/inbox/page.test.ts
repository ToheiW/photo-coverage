import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { InboxItem } from "$lib/api";

const mocks = vi.hoisted(() => ({
  listInbox: vi.fn<() => Promise<InboxItem[]>>(),
  importToInbox: vi.fn(),
  trashInboxItems: vi.fn(),
  trashImportOriginals: vi.fn(),
  copyPhotoToClipboard: vi.fn(),
  openDialog: vi.fn(),
  revealItemInDir: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => mocks.openDialog(...args),
}));

vi.mock("@tauri-apps/plugin-opener", () => ({
  revealItemInDir: (...args: unknown[]) => mocks.revealItemInDir(...args),
}));

vi.mock("$lib/api", async () => {
  const actual = await vi.importActual<typeof import("$lib/api")>("$lib/api");
  return {
    ...actual,
    api: {
      ...actual.api,
      listInbox: () => mocks.listInbox(),
      importToInbox: (paths: string[]) => mocks.importToInbox(paths),
      trashInboxItems: (paths: string[]) => mocks.trashInboxItems(paths),
      trashImportOriginals: (paths: string[]) => mocks.trashImportOriginals(paths),
      copyPhotoToClipboard: (path: string) => mocks.copyPhotoToClipboard(path),
    },
  };
});

import { inbox } from "$lib/inbox.svelte";
import InboxPage from "./+page.svelte";

const sampleItems: InboxItem[] = [
  {
    relativePath: "Sports Day/race.jpg",
    path: "/vault/inbox/Sports Day/race.jpg",
    fileName: "race.jpg",
    subfolder: "Sports Day",
    modifiedMs: 2000,
    sizeBytes: 1200,
  },
  {
    relativePath: "older.jpg",
    path: "/vault/inbox/older.jpg",
    fileName: "older.jpg",
    subfolder: null,
    modifiedMs: 1000,
    sizeBytes: 900,
  },
  {
    relativePath: "newer.jpg",
    path: "/vault/inbox/newer.jpg",
    fileName: "newer.jpg",
    subfolder: null,
    modifiedMs: 3000,
    sizeBytes: 1500,
  },
];

beforeEach(() => {
  vi.clearAllMocks();
  inbox.reset();
  mocks.listInbox.mockResolvedValue(sampleItems);
  mocks.trashInboxItems.mockResolvedValue(1);
  mocks.revealItemInDir.mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
});

describe("Inbox screen", () => {
  it("renders dropped subfolders as named groups and loose root files newest-first", async () => {
    render(InboxPage);

    const sportsGroup = await screen.findByRole("region", { name: "Sports Day" });
    expect(within(sportsGroup).getByText("race.jpg")).toBeTruthy();

    const looseGroup = screen.getByRole("region", { name: "Loose photos" });
    const looseButtons = within(looseGroup).getAllByRole("button", {
      name: /^Preview /,
    });
    expect(looseButtons.map((btn) => btn.getAttribute("aria-label"))).toEqual([
      "Preview newer.jpg",
      "Preview older.jpg",
    ]);
  });

  it("opens PhotoLightbox on click, steps through photos, reveals in Finder, and discards to OS Trash", async () => {
    render(InboxPage);

    await fireEvent.click(
      await screen.findByRole("button", { name: "Preview race.jpg" }),
    );

    const dialog = screen.getByRole("dialog", { name: "Photo viewer: race.jpg" });
    expect(within(dialog).getByText("1 of 3")).toBeTruthy();

    // Discard directly from PhotoLightbox.
    mocks.listInbox.mockResolvedValue(sampleItems.slice(1));
    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Move to Trash" }),
    );

    expect(mocks.trashInboxItems).toHaveBeenCalledWith(["Sports Day/race.jpg"]);
    expect(screen.queryByRole("region", { name: "Sports Day" })).toBeNull();

    await fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).toBeNull();

    // Reveal a loose file in Finder.
    await fireEvent.click(
      screen.getByRole("button", { name: "Reveal newer.jpg in Finder" }),
    );
    expect(mocks.revealItemInDir).toHaveBeenCalledWith("/vault/inbox/newer.jpg");

    // Discard from card button.
    mocks.listInbox.mockResolvedValue([sampleItems[1]]);
    await fireEvent.click(
      screen.getByRole("button", { name: "Move newer.jpg to Trash" }),
    );
    expect(mocks.trashInboxItems).toHaveBeenCalledWith(["newer.jpg"]);
  });
});
