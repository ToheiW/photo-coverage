import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ActivitySummary, Category, InboxItem, Semester, TriageOutcome } from "$lib/api";

const mocks = vi.hoisted(() => ({
  listInbox: vi.fn<() => Promise<InboxItem[]>>(),
  importToInbox: vi.fn(),
  triageInboxToActivity: vi.fn<
    (relativePaths: string[], activityId: number) => Promise<TriageOutcome>
  >(),
  triageInboxToUnassigned: vi.fn<
    (relativePaths: string[]) => Promise<TriageOutcome>
  >(),
  trashInboxItems: vi.fn(),
  trashImportOriginals: vi.fn(),
  copyPhotoToClipboard: vi.fn(),
  listActivities: vi.fn<(semesterId: number | null) => Promise<ActivitySummary[]>>(),
  createActivity: vi.fn(),
  listCategories: vi.fn<() => Promise<Category[]>>(),
  openDialog: vi.fn(),
  revealItemInDir: vi.fn(),
}));

vi.mock("$lib/dragDrop", () => ({
  onFileDrop: () => () => {},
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
      triageInboxToActivity: (paths: string[], activityId: number) =>
        mocks.triageInboxToActivity(paths, activityId),
      triageInboxToUnassigned: (paths: string[]) =>
        mocks.triageInboxToUnassigned(paths),
      trashInboxItems: (paths: string[]) => mocks.trashInboxItems(paths),
      trashImportOriginals: (paths: string[]) => mocks.trashImportOriginals(paths),
      copyPhotoToClipboard: (path: string) => mocks.copyPhotoToClipboard(path),
      listActivities: (semesterId: number | null) =>
        mocks.listActivities(semesterId),
      createActivity: (input: unknown) => mocks.createActivity(input),
      listCategories: () => mocks.listCategories(),
    },
  };
});

import { inbox } from "$lib/inbox.svelte";
import { semesters } from "$lib/semesters.svelte";
import InboxPage from "./+page.svelte";

const springSemester: Semester = {
  id: 1,
  name: "Spring 2026",
  startDate: "2026-01-01",
  endDate: "2026-06-30",
  activityCount: 1,
};

const sampleActivities: ActivitySummary[] = [
  {
    id: 42,
    name: "Sports Day",
    description: null,
    picturePath: null,
    date: "2026-05-01",
    semesterId: 1,
    semesterName: "Spring 2026",
    categoryId: 1,
    categoryName: "IB",
    rosterCount: 15,
    photographedCount: 4,
    missingStudents: [],
  },
];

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
  semesters.semesters = [springSemester];
  semesters.selectedId = springSemester.id;
  semesters.loaded = true;
  mocks.listInbox.mockResolvedValue(sampleItems);
  mocks.triageInboxToActivity.mockResolvedValue({
    moved: 1,
    duplicatesSkipped: 0,
    photoIds: [101],
  });
  mocks.triageInboxToUnassigned.mockResolvedValue({
    moved: 1,
    duplicatesSkipped: 0,
    photoIds: [102],
  });
  mocks.trashInboxItems.mockResolvedValue(1);
  mocks.revealItemInDir.mockResolvedValue(undefined);
  mocks.listActivities.mockResolvedValue(sampleActivities);
  mocks.listCategories.mockResolvedValue([{ id: 1, name: "IB" }]);
  mocks.createActivity.mockResolvedValue(77);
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

  it("supports click, Cmd-click, Shift-click range, Select group, Select all, and Clear", async () => {
    render(InboxPage);

    const selectRace = await screen.findByRole("button", { name: "Select race.jpg" });
    const selectNewer = screen.getByRole("button", { name: "Select newer.jpg" });
    const selectOlder = screen.getByRole("button", { name: "Select older.jpg" });

    // Triage bar is hidden until at least one photo is selected.
    expect(screen.queryByRole("toolbar", { name: "Inbox triage actions" })).toBeNull();

    // Plain click selects one photo.
    await fireEvent.click(selectRace);
    const toolbar = screen.getByRole("toolbar", { name: "Inbox triage actions" });
    expect(within(toolbar).getByText("1 photo selected")).toBeTruthy();

    // Cmd-click toggles an additional photo into the selection.
    await fireEvent.click(selectOlder, { metaKey: true });
    expect(within(toolbar).getByText("2 photos selected")).toBeTruthy();

    // Cmd-click on already-selected photo removes it.
    await fireEvent.click(selectOlder, { metaKey: true });
    expect(within(toolbar).getByText("1 photo selected")).toBeTruthy();

    // Shift-click selects contiguous range from anchor (race.jpg) to older.jpg (all 3).
    await fireEvent.click(selectOlder, { shiftKey: true });
    expect(within(toolbar).getByText("3 photos selected")).toBeTruthy();

    // Clear resets selection and hides the sticky triage bar.
    await fireEvent.click(within(toolbar).getByRole("button", { name: "Clear" }));
    expect(screen.queryByRole("toolbar", { name: "Inbox triage actions" })).toBeNull();

    // Per-subfolder "Select group" selects all photos in Sports Day.
    const sportsGroup = screen.getByRole("region", { name: "Sports Day" });
    await fireEvent.click(
      within(sportsGroup).getByRole("button", { name: "Select group" }),
    );
    expect(
      within(screen.getByRole("toolbar", { name: "Inbox triage actions" })).getByText(
        "1 photo selected",
      ),
    ).toBeTruthy();
    expect(selectRace.getAttribute("aria-pressed")).toBe("true");
    expect(selectNewer.getAttribute("aria-pressed")).toBe("false");

    // Select all selects every Inbox photo.
    await fireEvent.click(screen.getByRole("button", { name: "Select all" }));
    expect(
      within(screen.getByRole("toolbar", { name: "Inbox triage actions" })).getByText(
        "3 photos selected",
      ),
    ).toBeTruthy();
  });

  it("assigns selected photos via the activity picker (including duplicate notice) and supports Move to Unassigned and Move to Trash", async () => {
    render(InboxPage);

    // Select two photos and assign to an existing activity with 1 duplicate skipped.
    await fireEvent.click(await screen.findByRole("button", { name: "Select race.jpg" }));
    await fireEvent.click(screen.getByRole("button", { name: "Select newer.jpg" }), {
      metaKey: true,
    });

    const toolbar = screen.getByRole("toolbar", { name: "Inbox triage actions" });
    await fireEvent.click(
      within(toolbar).getByRole("button", { name: "Assign to activity…" }),
    );

    const picker = await screen.findByRole("dialog", { name: "Assign to activity" });
    mocks.triageInboxToActivity.mockResolvedValueOnce({
      moved: 1,
      duplicatesSkipped: 1,
      photoIds: [201],
    });
    mocks.listInbox.mockResolvedValueOnce([sampleItems[2], sampleItems[1]]);

    await fireEvent.click(within(picker).getByRole("button", { name: /Sports Day/ }));

    expect(mocks.triageInboxToActivity).toHaveBeenCalledWith(
      ["Sports Day/race.jpg", "newer.jpg"],
      42,
    );
    expect(
      await screen.findByText(/Assigned 1 photo to Sports Day.*1 duplicate already in Vault/i),
    ).toBeTruthy();

    // Move to Unassigned from sticky triage bar.
    await fireEvent.click(screen.getByRole("button", { name: "Select older.jpg" }));
    const toolbar2 = screen.getByRole("toolbar", { name: "Inbox triage actions" });
    mocks.triageInboxToUnassigned.mockResolvedValueOnce({
      moved: 1,
      duplicatesSkipped: 0,
      photoIds: [202],
    });
    mocks.listInbox.mockResolvedValueOnce([sampleItems[2]]);
    await fireEvent.click(
      within(toolbar2).getByRole("button", { name: "Move to Unassigned" }),
    );

    expect(mocks.triageInboxToUnassigned).toHaveBeenCalledWith(["older.jpg"]);
    expect(await screen.findByText(/Moved 1 photo to Unassigned/i)).toBeTruthy();

    // Move to Trash from sticky triage bar.
    await fireEvent.click(screen.getByRole("button", { name: "Select newer.jpg" }));
    const toolbar3 = screen.getByRole("toolbar", { name: "Inbox triage actions" });
    mocks.trashInboxItems.mockResolvedValueOnce(1);
    mocks.listInbox.mockResolvedValueOnce([]);
    await fireEvent.click(
      within(toolbar3).getByRole("button", { name: "Move to Trash" }),
    );

    expect(mocks.trashInboxItems).toHaveBeenCalledWith(["newer.jpg"]);
    expect(await screen.findByText("Your Inbox is clear")).toBeTruthy();
  });

  it("creates a new activity inline from the picker and immediately assigns selected Inbox photos", async () => {
    render(InboxPage);

    await fireEvent.click(await screen.findByRole("button", { name: "Select race.jpg" }));
    const toolbar = screen.getByRole("toolbar", { name: "Inbox triage actions" });
    await fireEvent.click(
      within(toolbar).getByRole("button", { name: "Assign to activity…" }),
    );

    const picker = await screen.findByRole("dialog", { name: "Assign to activity" });
    await fireEvent.click(within(picker).getByRole("button", { name: "+ New activity…" }));

    const formDialog = await screen.findByRole("dialog", { name: "New activity" });
    await fireEvent.input(within(formDialog).getByLabelText("Name"), {
      target: { value: "Art Walk" },
    });

    mocks.triageInboxToActivity.mockResolvedValueOnce({
      moved: 1,
      duplicatesSkipped: 0,
      photoIds: [301],
    });
    mocks.listInbox.mockResolvedValueOnce(sampleItems.slice(1));

    await fireEvent.click(
      within(formDialog).getByRole("button", { name: "Create activity" }),
    );

    expect(mocks.createActivity).toHaveBeenCalledWith(
      expect.objectContaining({ name: "Art Walk", semesterId: 1 }),
    );
    expect(mocks.triageInboxToActivity).toHaveBeenCalledWith(
      ["Sports Day/race.jpg"],
      77,
    );
    expect(await screen.findByText(/Assigned 1 photo to Art Walk/i)).toBeTruthy();
  });
});
