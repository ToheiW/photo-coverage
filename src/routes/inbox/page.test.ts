import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type {
  ActivitySummary,
  Category,
  ExportOutcome,
  InboxItem,
  Semester,
  TriageOutcome,
  UnassignedPhoto,
} from "$lib/api";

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
  listUnassignedPhotos: vi.fn<() => Promise<UnassignedPhoto[]>>(),
  assignPhotosToActivity: vi.fn<
    (photoIds: number[], activityId: number) => Promise<number>
  >(),
  trashPhotos: vi.fn<(photoIds: number[]) => Promise<number>>(),
  exportPhotos: vi.fn<
    (photoIds: number[], destination: string) => Promise<ExportOutcome>
  >(),
  copyPhotoToClipboard: vi.fn(),
  listActivities: vi.fn<(semesterId: number | null) => Promise<ActivitySummary[]>>(),
  createActivity: vi.fn(),
  listCategories: vi.fn<() => Promise<Category[]>>(),
  getVaultStatus: vi.fn(),
  openDialog: vi.fn(),
  revealItemInDir: vi.fn(),
  replaceState: vi.fn(),
}));

vi.mock("$app/navigation", () => ({
  replaceState: (...args: unknown[]) => mocks.replaceState(...args),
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
      listUnassignedPhotos: () => mocks.listUnassignedPhotos(),
      assignPhotosToActivity: (photoIds: number[], activityId: number) =>
        mocks.assignPhotosToActivity(photoIds, activityId),
      trashPhotos: (photoIds: number[]) => mocks.trashPhotos(photoIds),
      exportPhotos: (photoIds: number[], destination: string) =>
        mocks.exportPhotos(photoIds, destination),
      copyPhotoToClipboard: (path: string) => mocks.copyPhotoToClipboard(path),
      listActivities: (semesterId: number | null) =>
        mocks.listActivities(semesterId),
      createActivity: (input: unknown) => mocks.createActivity(input),
      listCategories: () => mocks.listCategories(),
      getVaultStatus: () => mocks.getVaultStatus(),
    },
  };
});

import { inbox } from "$lib/inbox.svelte";
import { unassigned } from "$lib/unassigned.svelte";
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

const sampleUnassigned: UnassignedPhoto[] = [
  {
    id: 501,
    path: "/vault/assets/photos/501/campus.jpg",
    fileName: "campus.jpg",
    exists: true,
  },
  {
    id: 502,
    path: "/vault/assets/photos/502/garden.jpg",
    fileName: "garden.jpg",
    exists: true,
  },
  {
    id: 503,
    path: "/vault/assets/photos/503/missing.jpg",
    fileName: "missing.jpg",
    exists: false,
  },
];

beforeEach(() => {
  vi.clearAllMocks();
  inbox.reset();
  unassigned.reset();
  semesters.semesters = [springSemester];
  semesters.selectedId = springSemester.id;
  semesters.loaded = true;
  mocks.listInbox.mockResolvedValue(sampleItems);
  mocks.listUnassignedPhotos.mockResolvedValue(sampleUnassigned);
  mocks.assignPhotosToActivity.mockResolvedValue(1);
  mocks.trashPhotos.mockResolvedValue(1);
  mocks.exportPhotos.mockResolvedValue({ copied: 1, missing: [] });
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
  mocks.getVaultStatus.mockResolvedValue({ state: "ready", vaultPath: "/vault" });
  window.history.replaceState(null, "", "/inbox");
});

afterEach(() => {
  cleanup();
});

describe("Inbox screen", () => {
  it("renders dropped subfolders as named groups and individual root photos newest-first", async () => {
    render(InboxPage);

    const sportsGroup = await screen.findByRole("region", { name: "Sports Day" });
    expect(within(sportsGroup).getByText("race.jpg")).toBeTruthy();

    const rootGroup = screen.getByRole("region", { name: "Individual photos" });
    const rootButtons = within(rootGroup).getAllByRole("button", {
      name: /^Preview /,
    });
    expect(rootButtons.map((btn) => btn.getAttribute("aria-label"))).toEqual([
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

    // Discard from card button emits StatusNotice naming the file and macOS Trash.
    mocks.listInbox.mockResolvedValue([sampleItems[1]]);
    await fireEvent.click(
      screen.getByRole("button", { name: "Move newer.jpg to Trash" }),
    );
    expect(mocks.trashInboxItems).toHaveBeenCalledWith(["newer.jpg"]);
    expect(await screen.findByText("Moved newer.jpg to macOS Trash.")).toBeTruthy();
  });

  it("supports click, checkbox toggle, Cmd-click, Shift-click range, toggleable Select group, Select all, and Clear", async () => {
    render(InboxPage);

    const selectRace = await screen.findByRole("button", { name: "Select race.jpg" });
    const selectNewer = screen.getByRole("button", { name: "Select newer.jpg" });
    const selectOlder = screen.getByRole("button", { name: "Select older.jpg" });

    // Filing bar is hidden until at least one photo is selected.
    expect(screen.queryByRole("toolbar", { name: "Inbox filing actions" })).toBeNull();

    // Plain click selects one photo.
    await fireEvent.click(selectRace);
    const toolbar = screen.getByRole("toolbar", { name: "Inbox filing actions" });
    expect(within(toolbar).getByText("1 photo selected")).toBeTruthy();

    // Checkbox toggle adds a second photo without wiping the first.
    await fireEvent.click(
      screen.getByRole("checkbox", { name: "Add newer.jpg to selection" }),
    );
    expect(within(toolbar).getByText("2 photos selected")).toBeTruthy();

    // Checkbox toggle removes an already-selected photo.
    await fireEvent.click(
      screen.getByRole("checkbox", { name: "Deselect newer.jpg" }),
    );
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

    // Clear resets selection and hides the sticky filing bar.
    await fireEvent.click(within(toolbar).getByRole("button", { name: "Clear" }));
    expect(screen.queryByRole("toolbar", { name: "Inbox filing actions" })).toBeNull();

    // Per-subfolder "Select group" toggles to "Deselect group".
    const sportsGroup = screen.getByRole("region", { name: "Sports Day" });
    const sportsGroupBtn = within(sportsGroup).getByRole("button", {
      name: "Select group",
    });
    await fireEvent.click(sportsGroupBtn);
    expect(
      within(screen.getByRole("toolbar", { name: "Inbox filing actions" })).getByText(
        "1 photo selected",
      ),
    ).toBeTruthy();
    expect(selectRace.getAttribute("aria-pressed")).toBe("true");
    expect(selectNewer.getAttribute("aria-pressed")).toBe("false");
    expect(sportsGroupBtn.textContent?.trim()).toBe("Deselect group");

    // Clicking "Deselect group" removes that group's photos.
    await fireEvent.click(sportsGroupBtn);
    expect(screen.queryByRole("toolbar", { name: "Inbox filing actions" })).toBeNull();

    // Individual photos group also supports Select group.
    const rootGroup = screen.getByRole("region", { name: "Individual photos" });
    await fireEvent.click(
      within(rootGroup).getByRole("button", { name: "Select group" }),
    );
    expect(
      within(screen.getByRole("toolbar", { name: "Inbox filing actions" })).getByText(
        "2 photos selected",
      ),
    ).toBeTruthy();

    // Select all selects every Inbox photo.
    await fireEvent.click(screen.getByRole("button", { name: "Select all" }));
    expect(
      within(screen.getByRole("toolbar", { name: "Inbox filing actions" })).getByText(
        "3 photos selected",
      ),
    ).toBeTruthy();
  });

  it("assigns selected photos via the activity picker (including duplicate notice and Open activity link) and supports Move to Unassigned and Move to Trash", async () => {
    render(InboxPage);

    // Select two photos and assign to an existing activity with 1 duplicate skipped.
    await fireEvent.click(await screen.findByRole("button", { name: "Select race.jpg" }));
    await fireEvent.click(screen.getByRole("button", { name: "Select newer.jpg" }), {
      metaKey: true,
    });

    const toolbar = screen.getByRole("toolbar", { name: "Inbox filing actions" });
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
      await screen.findByText(
        /Assigned 1 photo to Sports Day.*1 duplicate already in Vault left in Inbox/i,
      ),
    ).toBeTruthy();
    const openLink = screen.getByRole("link", { name: "Open activity" });
    expect(openLink.getAttribute("href")).toBe("/activities/42");

    // Move to Unassigned from sticky filing bar.
    await fireEvent.click(screen.getByRole("button", { name: "Select older.jpg" }));
    const toolbar2 = screen.getByRole("toolbar", { name: "Inbox filing actions" });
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

    // Move to Trash from sticky filing bar.
    await fireEvent.click(screen.getByRole("button", { name: "Select newer.jpg" }));
    const toolbar3 = screen.getByRole("toolbar", { name: "Inbox filing actions" });
    mocks.trashInboxItems.mockResolvedValueOnce(1);
    mocks.listInbox.mockResolvedValueOnce([]);
    await fireEvent.click(
      within(toolbar3).getByRole("button", { name: "Move to Trash" }),
    );

    expect(mocks.trashInboxItems).toHaveBeenCalledWith(["newer.jpg"]);
    expect(await screen.findByText("Your Inbox is clear")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Open Inbox folder" })).toBeTruthy();
  });

  it("creates a new activity inline from the picker and immediately assigns selected Inbox photos", async () => {
    render(InboxPage);

    await fireEvent.click(await screen.findByRole("button", { name: "Select race.jpg" }));
    const toolbar = screen.getByRole("toolbar", { name: "Inbox filing actions" });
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

  it("shows sibling Inbox and Unassigned tabs with live counts and switches between them", async () => {
    render(InboxPage);

    const tablist = await screen.findByRole("tablist", { name: "Inbox views" });
    const inboxTab = within(tablist).getByRole("tab", { name: /Inbox/ });
    const unassignedTab = within(tablist).getByRole("tab", { name: /Unassigned/ });

    expect(inboxTab.getAttribute("aria-selected")).toBe("true");
    expect(unassignedTab.getAttribute("aria-selected")).toBe("false");
    expect(await within(inboxTab).findByText("3")).toBeTruthy();
    expect(await within(unassignedTab).findByText("3")).toBeTruthy();

    // Switch to Unassigned tab.
    await fireEvent.click(unassignedTab);
    expect(unassignedTab.getAttribute("aria-selected")).toBe("true");
    expect(inboxTab.getAttribute("aria-selected")).toBe("false");

    // Shows all 3 unassigned photos, flagging missing.jpg cleanly.
    expect(await screen.findByText("campus.jpg")).toBeTruthy();
    expect(screen.getByText("garden.jpg")).toBeTruthy();
    expect(screen.getByText("missing.jpg")).toBeTruthy();
    expect(screen.getByText("Missing file")).toBeTruthy();
    expect(
      (
        screen.getByRole("button", {
          name: "Reveal missing.jpg in Finder",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);

    // Switch back to Inbox tab.
    await fireEvent.click(inboxTab);
    expect(await screen.findByRole("region", { name: "Sports Day" })).toBeTruthy();
  });

  it("supports multi-select and PhotoLightbox preview in the Unassigned tab", async () => {
    render(InboxPage);

    const tablist = await screen.findByRole("tablist", { name: "Inbox views" });
    await fireEvent.click(within(tablist).getByRole("tab", { name: /Unassigned/ }));

    const selectCampus = await screen.findByRole("button", { name: "Select campus.jpg" });
    const selectGarden = screen.getByRole("button", { name: "Select garden.jpg" });
    const selectMissing = screen.getByRole("button", { name: "Select missing.jpg" });

    expect(screen.queryByRole("toolbar", { name: "Unassigned photo actions" })).toBeNull();

    // Plain click selects one photo.
    await fireEvent.click(selectCampus);
    const toolbar = screen.getByRole("toolbar", { name: "Unassigned photo actions" });
    expect(within(toolbar).getByText("1 photo selected")).toBeTruthy();

    // Cmd-click adds and removes a photo.
    await fireEvent.click(selectMissing, { metaKey: true });
    expect(within(toolbar).getByText("2 photos selected")).toBeTruthy();
    await fireEvent.click(selectMissing, { metaKey: true });
    expect(within(toolbar).getByText("1 photo selected")).toBeTruthy();

    // Shift-click selects contiguous range (all 3).
    await fireEvent.click(selectMissing, { shiftKey: true });
    expect(within(toolbar).getByText("3 photos selected")).toBeTruthy();

    // Clear hides the sticky action bar.
    await fireEvent.click(within(toolbar).getByRole("button", { name: "Clear" }));
    expect(screen.queryByRole("toolbar", { name: "Unassigned photo actions" })).toBeNull();

    // Select all selects every Unassigned photo.
    await fireEvent.click(screen.getByRole("button", { name: "Select all" }));
    expect(
      within(screen.getByRole("toolbar", { name: "Unassigned photo actions" })).getByText(
        "3 photos selected",
      ),
    ).toBeTruthy();
    expect(selectGarden.getAttribute("aria-pressed")).toBe("true");

    // Open PhotoLightbox preview and discard from lightbox.
    await fireEvent.click(screen.getByRole("button", { name: "Preview campus.jpg" }));
    const dialog = screen.getByRole("dialog", { name: "Photo viewer: campus.jpg" });
    expect(within(dialog).getByText("1 of 3")).toBeTruthy();

    mocks.trashPhotos.mockResolvedValueOnce(1);
    mocks.listUnassignedPhotos.mockResolvedValueOnce(sampleUnassigned.slice(1));
    await fireEvent.click(within(dialog).getByRole("button", { name: "Move to Trash" }));
    expect(mocks.trashPhotos).toHaveBeenCalledWith([501]);

    await fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("assigns Unassigned photos to an existing activity or inline new activity, exports, and moves to Trash", async () => {
    render(InboxPage);

    const tablist = await screen.findByRole("tablist", { name: "Inbox views" });
    await fireEvent.click(within(tablist).getByRole("tab", { name: /Unassigned/ }));

    // 1. Export selected Unassigned photos to a chosen folder.
    await fireEvent.click(await screen.findByRole("button", { name: "Select campus.jpg" }));
    await fireEvent.click(screen.getByRole("button", { name: "Select missing.jpg" }), {
      metaKey: true,
    });

    mocks.openDialog.mockResolvedValueOnce("/tmp/export-dir");
    mocks.exportPhotos.mockResolvedValueOnce({ copied: 1, missing: ["missing.jpg"] });
    const toolbar = screen.getByRole("toolbar", { name: "Unassigned photo actions" });
    await fireEvent.click(within(toolbar).getByRole("button", { name: "Export copies…" }));

    expect(mocks.openDialog).toHaveBeenCalledWith(
      expect.objectContaining({ directory: true }),
    );
    expect(mocks.exportPhotos).toHaveBeenCalledWith([501, 503], "/tmp/export-dir");
    expect(
      await screen.findByText(/Exported 1 photo to export-dir.*1 missing skipped/i),
    ).toBeTruthy();
    const revealExportBtn = screen.getByRole("button", { name: "Reveal in Finder" });
    await fireEvent.click(revealExportBtn);
    expect(mocks.revealItemInDir).toHaveBeenCalledWith("/tmp/export-dir");

    // 2. Assign selected photo to an existing activity via ActivityPickerModal.
    await fireEvent.click(screen.getByRole("button", { name: "Select campus.jpg" }));
    await fireEvent.click(
      within(screen.getByRole("toolbar", { name: "Unassigned photo actions" })).getByRole(
        "button",
        { name: "Assign to activity…" },
      ),
    );

    const picker = await screen.findByRole("dialog", { name: "Assign to activity" });
    mocks.assignPhotosToActivity.mockResolvedValueOnce(1);
    mocks.listUnassignedPhotos.mockResolvedValueOnce(sampleUnassigned.slice(1));
    await fireEvent.click(within(picker).getByRole("button", { name: /Sports Day/ }));

    expect(mocks.assignPhotosToActivity).toHaveBeenCalledWith([501], 42);
    expect(await screen.findByText(/Assigned 1 photo to Sports Day/i)).toBeTruthy();

    // 3. Create a new activity inline and immediately assign selected Unassigned photo.
    await fireEvent.click(screen.getByRole("button", { name: "Select garden.jpg" }));
    await fireEvent.click(
      within(screen.getByRole("toolbar", { name: "Unassigned photo actions" })).getByRole(
        "button",
        { name: "Assign to activity…" },
      ),
    );
    const picker2 = await screen.findByRole("dialog", { name: "Assign to activity" });
    await fireEvent.click(within(picker2).getByRole("button", { name: "+ New activity…" }));

    const formDialog = await screen.findByRole("dialog", { name: "New activity" });
    await fireEvent.input(within(formDialog).getByLabelText("Name"), {
      target: { value: "Garden Club" },
    });
    mocks.assignPhotosToActivity.mockResolvedValueOnce(1);
    mocks.listUnassignedPhotos.mockResolvedValueOnce([sampleUnassigned[2]]);
    await fireEvent.click(
      within(formDialog).getByRole("button", { name: "Create activity" }),
    );

    expect(mocks.createActivity).toHaveBeenCalledWith(
      expect.objectContaining({ name: "Garden Club", semesterId: 1 }),
    );
    expect(mocks.assignPhotosToActivity).toHaveBeenCalledWith([502], 77);
    expect(await screen.findByText(/Assigned 1 photo to Garden Club/i)).toBeTruthy();

    // 4. Move remaining Unassigned photo to Trash from sticky action bar.
    await fireEvent.click(screen.getByRole("button", { name: "Select missing.jpg" }));
    mocks.trashPhotos.mockResolvedValueOnce(1);
    mocks.listUnassignedPhotos.mockResolvedValueOnce([]);
    await fireEvent.click(
      within(screen.getByRole("toolbar", { name: "Unassigned photo actions" })).getByRole(
        "button",
        { name: "Move to Trash" },
      ),
    );

    expect(mocks.trashPhotos).toHaveBeenCalledWith([503]);
    expect(await screen.findByText("No Unassigned photos")).toBeTruthy();
  });

  it("displays triage errors inline inside ActivityPickerModal for both Inbox and Unassigned", async () => {
    render(InboxPage);

    // 1. Inbox triage error surfaces inside ActivityPickerModal.
    await fireEvent.click(await screen.findByRole("button", { name: "Select race.jpg" }));
    await fireEvent.click(
      within(screen.getByRole("toolbar", { name: "Inbox filing actions" })).getByRole(
        "button",
        { name: "Assign to activity…" },
      ),
    );
    const picker = await screen.findByRole("dialog", { name: "Assign to activity" });
    mocks.triageInboxToActivity.mockRejectedValueOnce(new Error("File was removed in Finder"));
    await fireEvent.click(within(picker).getByRole("button", { name: /Sports Day/ }));
    expect(await within(picker).findByText("File was removed in Finder")).toBeTruthy();

    await fireEvent.click(within(picker).getByRole("button", { name: "Close" }));

    // 2. Unassigned assignment error surfaces inside ActivityPickerModal.
    const tablist = screen.getByRole("tablist", { name: "Inbox views" });
    await fireEvent.click(within(tablist).getByRole("tab", { name: /Unassigned/ }));
    await fireEvent.click(await screen.findByRole("button", { name: "Select campus.jpg" }));
    await fireEvent.click(
      within(screen.getByRole("toolbar", { name: "Unassigned photo actions" })).getByRole(
        "button",
        { name: "Assign to activity…" },
      ),
    );
    const picker2 = await screen.findByRole("dialog", { name: "Assign to activity" });
    mocks.assignPhotosToActivity.mockRejectedValueOnce(new Error("Target activity deleted"));
    await fireEvent.click(within(picker2).getByRole("button", { name: /Sports Day/ }));
    expect(await within(picker2).findByText("Target activity deleted")).toBeTruthy();
  });

  it("resets stale lightboxIndex when Inbox empties externally so later refills do not reopen PhotoLightbox", async () => {
    render(InboxPage);

    await fireEvent.click(
      await screen.findByRole("button", { name: "Preview race.jpg" }),
    );
    expect(screen.getByRole("dialog", { name: "Photo viewer: race.jpg" })).toBeTruthy();

    // Inbox empties externally (e.g. Finder moved files out).
    mocks.listInbox.mockResolvedValueOnce([]);
    await inbox.load();
    expect(screen.queryByRole("dialog")).toBeNull();

    // Later new files arrive in Inbox: PhotoLightbox must stay closed.
    mocks.listInbox.mockResolvedValueOnce([sampleItems[0]]);
    await inbox.load();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("guards tile Trash against concurrent clicks while triaging", async () => {
    let resolveTrash!: (value: number) => void;
    mocks.trashInboxItems.mockImplementationOnce(
      () =>
        new Promise<number>((resolve) => {
          resolveTrash = resolve;
        }),
    );

    render(InboxPage);
    const trashBtn = (await screen.findByRole("button", {
      name: "Move race.jpg to Trash",
    })) as HTMLButtonElement;

    await fireEvent.click(trashBtn);
    expect(trashBtn.disabled).toBe(true);
    await fireEvent.click(trashBtn);
    expect(mocks.trashInboxItems).toHaveBeenCalledTimes(1);

    resolveTrash(1);
    await vi.waitFor(() => {
      expect(trashBtn.disabled).toBe(false);
    });
  });

  it("guards inbox.trashOriginals against concurrent double-clicks", async () => {
    let resolveTrash!: (value: number) => void;
    mocks.trashImportOriginals.mockImplementationOnce(
      () =>
        new Promise<number>((resolve) => {
          resolveTrash = resolve;
        }),
    );

    inbox.importToast = {
      message: "Added 1 photo",
      verifiedOriginals: ["/tmp/orig.jpg"],
    };

    const p1 = inbox.trashOriginals();
    expect(inbox.trashingOriginals).toBe(true);
    const p2 = inbox.trashOriginals();
    expect(mocks.trashImportOriginals).toHaveBeenCalledTimes(1);

    resolveTrash(1);
    await Promise.all([p1, p2]);
    expect(inbox.trashingOriginals).toBe(false);
  });

  it("supports keyboard shortcuts (Cmd+A, A, Esc), Arrow-key tab switching, and bulk trash confirmation", async () => {
    render(InboxPage);
    await screen.findByRole("button", { name: "Select race.jpg" });

    // Heading matches active tab.
    expect(screen.getByRole("heading", { level: 1, name: "Inbox" })).toBeTruthy();

    // Cmd+A selects all Inbox photos.
    await fireEvent.keyDown(window, { key: "a", metaKey: true });
    const toolbar = screen.getByRole("toolbar", { name: "Inbox filing actions" });
    expect(within(toolbar).getByText("3 photos selected")).toBeTruthy();

    // Bulk trash (>1 photo) requires inline confirmation before trashing.
    await fireEvent.click(within(toolbar).getByRole("button", { name: "Move to Trash" }));
    expect(mocks.trashInboxItems).not.toHaveBeenCalled();
    expect(within(toolbar).getByText("Move 3 photos to macOS Trash?")).toBeTruthy();

    // Esc cancels bulk trash confirmation first without wiping selection.
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(within(toolbar).getByText("3 photos selected")).toBeTruthy();

    // Pressing A opens ActivityPickerModal.
    await fireEvent.keyDown(window, { key: "a" });
    const picker = await screen.findByRole("dialog", { name: "Assign to activity" });
    await fireEvent.click(within(picker).getByRole("button", { name: "Close" }));

    // Esc clears selection when no dialog or confirmation is open.
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("toolbar", { name: "Inbox filing actions" })).toBeNull();

    // ArrowRight on Inbox tab switches to Unassigned tab, updates heading & tabpanel, and syncs URL via replaceState.
    const inboxTab = screen.getByRole("tab", { name: /Inbox/ });
    await fireEvent.keyDown(inboxTab, { key: "ArrowRight" });
    expect(screen.getByRole("heading", { level: 1, name: "Unassigned" })).toBeTruthy();
    expect(screen.getByRole("tabpanel", { name: /Unassigned/ })).toBeTruthy();
    expect(mocks.replaceState).toHaveBeenCalledWith("/inbox?tab=unassigned", {});
  });

  it("renders a Retry recovery alert instead of a false empty state when Inbox load fails", async () => {
    mocks.listInbox.mockRejectedValueOnce(new Error("Vault disk unmounted"));
    render(InboxPage);

    const alert = await screen.findByRole("alert");
    expect(within(alert).getByText("Couldn't load Inbox")).toBeTruthy();
    expect(within(alert).getByText("Vault disk unmounted")).toBeTruthy();
    expect(screen.queryByText("Your Inbox is clear")).toBeNull();

    mocks.listInbox.mockResolvedValueOnce(sampleItems);
    await fireEvent.click(within(alert).getByRole("button", { name: "Retry" }));
    expect(await screen.findByRole("region", { name: "Sports Day" })).toBeTruthy();
  });

  it("drops stale concurrent inbox.load() responses and merges verifiedOriginals across consecutive imports", async () => {
    let resolveFirst!: (items: InboxItem[]) => void;
    let resolveSecond!: (items: InboxItem[]) => void;
    mocks.listInbox
      .mockImplementationOnce(
        () =>
          new Promise<InboxItem[]>((resolve) => {
            resolveFirst = resolve;
          }),
      )
      .mockImplementationOnce(
        () =>
          new Promise<InboxItem[]>((resolve) => {
            resolveSecond = resolve;
          }),
      );

    const p1 = inbox.load();
    const p2 = inbox.load();

    // Newer request resolves first with 1 item; older request resolves later with 3 items and must be ignored.
    resolveSecond([sampleItems[0]]);
    await p2;
    expect(inbox.items).toHaveLength(1);
    expect(inbox.hasLoaded).toBe(true);

    resolveFirst(sampleItems);
    await p1;
    expect(inbox.items).toHaveLength(1);

    // Consecutive imports merge verifiedOriginals while the toast is open.
    mocks.importToInbox
      .mockResolvedValueOnce({
        added: 1,
        duplicatesSkipped: 0,
        nonImagesSkipped: 0,
        verifiedOriginals: ["/tmp/a.jpg"],
      })
      .mockResolvedValueOnce({
        added: 1,
        duplicatesSkipped: 0,
        nonImagesSkipped: 0,
        verifiedOriginals: ["/tmp/b.jpg"],
      });
    mocks.listInbox.mockResolvedValue(sampleItems);

    await inbox.importPaths(["/tmp/a.jpg"]);
    await inbox.importPaths(["/tmp/b.jpg"]);
    expect(inbox.importToast?.verifiedOriginals).toEqual([
      "/tmp/a.jpg",
      "/tmp/b.jpg",
    ]);
  });

  it("catches dialog open() rejections in pickPhotos and shows a dismissible alert", async () => {
    render(InboxPage);
    await screen.findByRole("button", { name: "Select race.jpg" });

    mocks.openDialog.mockRejectedValueOnce(new Error("Dialog permission denied"));
    await fireEvent.click(screen.getByRole("button", { name: "Add photos…" }));

    const alert = await screen.findByRole("alert");
    expect(within(alert).getByText("Dialog permission denied")).toBeTruthy();
    await fireEvent.click(within(alert).getByRole("button", { name: "Dismiss error" }));
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
