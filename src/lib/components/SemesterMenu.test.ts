import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  listSemesters: vi.fn(),
  getSelectedSemester: vi.fn(),
  getOrphanActivityCount: vi.fn(),
  setSelectedSemester: vi.fn(),
  createSemester: vi.fn(),
  updateSemester: vi.fn(),
  deleteSemester: vi.fn(),
  assignOrphanActivities: vi.fn(),
}));

vi.mock("$lib/api", () => ({
  api: {
    listSemesters: () => mocks.listSemesters(),
    getSelectedSemester: () => mocks.getSelectedSemester(),
    getOrphanActivityCount: () => mocks.getOrphanActivityCount(),
    setSelectedSemester: (id: number | null) => mocks.setSelectedSemester(id),
    createSemester: (...args: unknown[]) => mocks.createSemester(...args),
    updateSemester: (...args: unknown[]) => mocks.updateSemester(...args),
    deleteSemester: (id: number) => mocks.deleteSemester(id),
    assignOrphanActivities: (name: string) =>
      mocks.assignOrphanActivities(name),
  },
  errorMessage: (cause: unknown) => String(cause),
}));

import { semesters } from "$lib/semesters.svelte";
import SemesterMenu from "./SemesterMenu.svelte";

beforeEach(() => {
  vi.clearAllMocks();
  mocks.listSemesters.mockResolvedValue([]);
  mocks.deleteSemester.mockResolvedValue(undefined);
  semesters.semesters = [
    {
      id: 1,
      name: "Spring 2026",
      startDate: null,
      endDate: null,
      activityCount: 3,
    },
    {
      id: 2,
      name: "Fall 2026",
      startDate: null,
      endDate: null,
      activityCount: 0,
    },
  ];
  semesters.selectedId = 1;
  semesters.loaded = true;
  semesters.error = null;
  semesters.orphanCount = 0;
});

afterEach(() => {
  cleanup();
});

describe("SemesterMenu", () => {
  it("opens a dialog popover, supports arrow-key navigation, and closes on Escape", async () => {
    render(SemesterMenu);

    const trigger = screen.getByRole("button", {
      name: "Semester: Spring 2026",
    });
    expect(trigger.getAttribute("aria-haspopup")).toBe("dialog");
    await fireEvent.click(trigger);

    const dialog = screen.getByRole("dialog", { name: "Choose semester" });
    expect(dialog).toBeTruthy();
    expect(trigger.getAttribute("aria-expanded")).toBe("true");

    const springBtn = within(dialog).getByRole("button", {
      name: /^Spring 2026/,
    });
    expect(springBtn.getAttribute("aria-current")).toBe("true");
    expect(document.activeElement).toBe(springBtn);

    await fireEvent.keyDown(dialog, { key: "ArrowDown" });
    expect(document.activeElement).toBe(
      within(dialog).getByRole("button", { name: /^Fall 2026/ }),
    );

    // Pressing Escape on the trigger or window closes the menu even with Tooltip wrapper.
    await fireEvent.keyDown(trigger, { key: "Escape" });

    expect(screen.queryByRole("dialog", { name: "Choose semester" })).toBeNull();
    expect(trigger.getAttribute("aria-expanded")).toBe("false");
  });

  it("disables Delete for non-empty semesters and requires inline confirmation for empty semesters", async () => {
    render(SemesterMenu);

    await fireEvent.click(
      screen.getByRole("button", { name: "Semester: Spring 2026" }),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: "Edit Spring 2026" }),
    );

    const editDialog = screen.getByRole("dialog", { name: "Edit semester" });
    const disabledDelete = within(editDialog).getByRole("button", {
      name: "Delete",
    }) as HTMLButtonElement;
    expect(disabledDelete.disabled).toBe(true);
    expect(
      within(editDialog).getByText(/Move or delete its 3 activities/),
    ).toBeTruthy();

    await fireEvent.click(
      within(editDialog).getByRole("button", { name: "Cancel" }),
    );

    // Empty semester requires two-step inline confirmation.
    await fireEvent.click(
      screen.getByRole("button", { name: "Semester: Spring 2026" }),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: "Edit Fall 2026" }),
    );
    const emptyDialog = screen.getByRole("dialog", { name: "Edit semester" });
    await fireEvent.click(
      within(emptyDialog).getByRole("button", { name: "Delete" }),
    );
    expect(mocks.deleteSemester).not.toHaveBeenCalled();
    expect(within(emptyDialog).getByText("Delete Fall 2026?")).toBeTruthy();

    await fireEvent.click(
      within(emptyDialog).getByRole("button", { name: "Confirm delete" }),
    );
    expect(mocks.deleteSemester).toHaveBeenCalledWith(2);
  });

  it("validates endDate >= startDate in the Semester form", async () => {
    render(SemesterMenu);

    await fireEvent.click(
      screen.getByRole("button", { name: "Semester: Spring 2026" }),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: "New semester…" }),
    );

    const dialog = screen.getByRole("dialog", { name: "New semester" });
    await fireEvent.input(within(dialog).getByLabelText("Name"), {
      target: { value: "Winter 2026" },
    });
    await fireEvent.input(within(dialog).getByLabelText("Starts (optional)"), {
      target: { value: "2026-09-10" },
    });
    await fireEvent.input(within(dialog).getByLabelText("Ends (optional)"), {
      target: { value: "2026-09-01" },
    });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));

    const alert = within(dialog).getByRole("alert");
    expect(alert.textContent).toContain(
      "End date must be on or after the start date.",
    );
    expect(mocks.createSemester).not.toHaveBeenCalled();
  });

  it("renders the Semester migration prompt in non-dismissible mode and shows an alert on empty submit", async () => {
    semesters.orphanCount = 2;
    render(SemesterMenu);

    const dialog = screen.getByRole("dialog", { name: "Name this semester" });
    expect(dialog).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Close" })).toBeNull();

    await fireEvent.click(screen.getByRole("presentation"));
    await fireEvent.keyDown(window, { key: "Escape" });

    expect(
      screen.getByRole("dialog", { name: "Name this semester" }),
    ).toBeTruthy();

    await fireEvent.input(within(dialog).getByLabelText("Semester"), {
      target: { value: "   " },
    });
    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Continue" }),
    );
    expect(within(dialog).getByRole("alert").textContent).toContain(
      "Give this semester a name.",
    );
  });
});
