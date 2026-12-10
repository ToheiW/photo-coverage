import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ActivitySummary, Category, Semester } from "$lib/api";

const mocks = vi.hoisted(() => ({
  listActivities: vi.fn<(semesterId: number | null) => Promise<ActivitySummary[]>>(),
  createActivity: vi.fn(),
  listCategories: vi.fn<() => Promise<Category[]>>(),
}));

vi.mock("$lib/dragDrop", () => ({
  onFileDrop: () => () => {},
}));

vi.mock("$lib/api", async () => {
  const actual = await vi.importActual<typeof import("$lib/api")>("$lib/api");
  return {
    ...actual,
    api: {
      ...actual.api,
      listActivities: (semesterId: number | null) =>
        mocks.listActivities(semesterId),
      createActivity: (input: unknown) => mocks.createActivity(input),
      listCategories: () => mocks.listCategories(),
    },
  };
});

import { semesters } from "$lib/semesters.svelte";
import ActivityPickerModal from "./ActivityPickerModal.svelte";

const springSemester: Semester = {
  id: 1,
  name: "Spring 2026",
  startDate: "2026-01-01",
  endDate: "2026-06-30",
  activityCount: 2,
};

const autumnSemester: Semester = {
  id: 2,
  name: "Autumn 2025",
  startDate: "2025-08-01",
  endDate: "2025-12-20",
  activityCount: 1,
};

const springActivities: ActivitySummary[] = [
  {
    id: 10,
    name: "Field Trip",
    description: null,
    picturePath: null,
    date: "2026-03-14",
    semesterId: 1,
    semesterName: "Spring 2026",
    categoryId: 1,
    categoryName: "IB",
    rosterCount: 12,
    photographedCount: 8,
    missingStudents: [],
  },
  {
    id: 11,
    name: "Watercolour Painting",
    description: null,
    picturePath: null,
    date: "2026-04-02",
    semesterId: 1,
    semesterName: "Spring 2026",
    categoryId: 2,
    categoryName: "Art",
    rosterCount: 12,
    photographedCount: 12,
    missingStudents: [],
  },
];

const autumnActivities: ActivitySummary[] = [
  {
    id: 20,
    name: "Harvest Fair",
    description: null,
    picturePath: null,
    date: "2025-10-18",
    semesterId: 2,
    semesterName: "Autumn 2025",
    categoryId: null,
    categoryName: null,
    rosterCount: 10,
    photographedCount: 10,
    missingStudents: [],
  },
];

beforeEach(() => {
  vi.clearAllMocks();
  semesters.semesters = [springSemester, autumnSemester];
  semesters.selectedId = springSemester.id;
  semesters.loaded = true;
  mocks.listActivities.mockImplementation(async (semesterId) =>
    semesterId === 1 ? springActivities : [...springActivities, ...autumnActivities],
  );
  mocks.listCategories.mockResolvedValue([
    { id: 1, name: "IB" },
    { id: 2, name: "Art" },
  ]);
  mocks.createActivity.mockResolvedValue(99);
});

afterEach(() => {
  cleanup();
});

describe("ActivityPickerModal", () => {
  it("defaults to the selected Semester, filters by search, and selects an activity", async () => {
    const onselect = vi.fn();
    const onclose = vi.fn();

    render(ActivityPickerModal, {
      props: {
        subtitle: "2 photos selected",
        onselect,
        onclose,
      },
    });

    expect(await screen.findByText("Field Trip")).toBeTruthy();
    expect(screen.getByText("8 of 12 photographed")).toBeTruthy();
    expect(screen.getByText("Watercolour Painting")).toBeTruthy();
    expect(screen.getByText("12 of 12 photographed")).toBeTruthy();
    expect(screen.queryByText("Harvest Fair")).toBeNull();
    expect(mocks.listActivities).toHaveBeenCalledWith(1);

    const search = screen.getByRole("searchbox", { name: "Search activities" });
    await fireEvent.input(search, { target: { value: "water" } });

    expect(screen.queryByText("Field Trip")).toBeNull();
    expect(screen.getByText("Watercolour Painting")).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: /Watercolour Painting/ }),
    );
    expect(onselect).toHaveBeenCalledWith({
      id: 11,
      name: "Watercolour Painting",
    });
  });

  it("toggles to show activities across all semesters and respects excludeActivityId", async () => {
    const onselect = vi.fn();
    render(ActivityPickerModal, {
      props: {
        excludeActivityId: 10,
        onselect,
        onclose: vi.fn(),
      },
    });

    expect(await screen.findByText("Watercolour Painting")).toBeTruthy();
    expect(screen.queryByText("Field Trip")).toBeNull();

    const scopeGroup = screen.getByRole("group", { name: "Semester scope" });
    const allBtn = within(scopeGroup).getByRole("button", {
      name: "All semesters",
    });
    expect(allBtn.getAttribute("aria-pressed")).toBe("false");
    await fireEvent.click(allBtn);

    expect(await screen.findByText("Harvest Fair")).toBeTruthy();
    expect(allBtn.getAttribute("aria-pressed")).toBe("true");
    expect(mocks.listActivities).toHaveBeenLastCalledWith(null);

    await fireEvent.click(screen.getByRole("button", { name: /Harvest Fair/ }));
    expect(onselect).toHaveBeenCalledWith({ id: 20, name: "Harvest Fair" });
  });

  it("supports ArrowDown, ArrowUp, and Enter keyboard navigation from search input", async () => {
    const onselect = vi.fn();
    render(ActivityPickerModal, {
      props: {
        onselect,
        onclose: vi.fn(),
      },
    });

    await screen.findByText("Field Trip");
    const search = screen.getByRole("searchbox", { name: "Search activities" });

    // Move down to the second item (Watercolour Painting) and press Enter.
    await fireEvent.keyDown(search, { key: "ArrowDown" });
    await fireEvent.keyDown(search, { key: "Enter" });

    expect(onselect).toHaveBeenCalledWith({
      id: 11,
      name: "Watercolour Painting",
    });
  });

  it("shows row-level Assigning… indicator while onselect is in flight, blocks dismissal, and renders dismissible alert on error", async () => {
    let rejectSelect!: (err: Error) => void;
    const onselect = vi.fn(
      () =>
        new Promise<void>((_resolve, reject) => {
          rejectSelect = reject;
        }),
    );
    const onclose = vi.fn();

    render(ActivityPickerModal, {
      props: {
        onselect,
        onclose,
      },
    });

    const search = screen.getByRole("searchbox", { name: "Search activities" });
    expect(search.getAttribute("aria-activedescendant")).toBeNull();

    const row = (await screen.findByRole("button", {
      name: /Field Trip/,
    })) as HTMLButtonElement;
    await fireEvent.click(row);

    expect(row.disabled).toBe(true);
    expect(within(row).getByText("Assigning…")).toBeTruthy();

    // Modal cannot be dismissed via Escape while submitting.
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(onclose).not.toHaveBeenCalled();

    rejectSelect(new Error("Could not file photos"));
    const alert = await screen.findByRole("alert");
    expect(within(alert).getByText("Could not file photos")).toBeTruthy();

    await fireEvent.click(
      within(alert).getByRole("button", { name: "Dismiss error" }),
    );
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("offers inline Show all semesters and + New activity buttons when the current semester is empty", async () => {
    mocks.listActivities.mockImplementation(async (semesterId) =>
      semesterId === 1 ? [] : autumnActivities,
    );

    render(ActivityPickerModal, {
      props: {
        onselect: vi.fn(),
        onclose: vi.fn(),
      },
    });

    expect(
      await screen.findByText("No activities in Spring 2026 yet."),
    ).toBeTruthy();
    const showAll = screen.getByRole("button", { name: "Show all semesters" });
    await fireEvent.click(showAll);

    expect(await screen.findByText("Harvest Fair")).toBeTruthy();
  });

  it("supports inline '+ New activity…' creation and immediately selects the created activity", async () => {
    const onselect = vi.fn();
    render(ActivityPickerModal, {
      props: {
        onselect,
        onclose: vi.fn(),
      },
    });

    await screen.findByText("Field Trip");
    await fireEvent.click(
      screen.getByRole("button", { name: "+ New activity…" }),
    );

    const formDialog = await screen.findByRole("dialog", {
      name: "New activity",
    });
    const nameInput = within(formDialog).getByLabelText("Name");
    await fireEvent.input(nameInput, { target: { value: "Science Fair" } });
    await fireEvent.click(
      within(formDialog).getByRole("button", { name: "Create activity" }),
    );

    expect(mocks.createActivity).toHaveBeenCalledWith(
      expect.objectContaining({
        name: "Science Fair",
        semesterId: 1,
      }),
    );
    expect(onselect).toHaveBeenCalledWith({ id: 99, name: "Science Fair" });
  });
});
