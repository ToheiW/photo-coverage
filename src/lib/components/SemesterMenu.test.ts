import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("$lib/api", () => ({
  api: {
    listSemesters: vi.fn(),
    getSelectedSemester: vi.fn(),
    getOrphanActivityCount: vi.fn(),
    setSelectedSemester: vi.fn(),
    createSemester: vi.fn(),
    updateSemester: vi.fn(),
    deleteSemester: vi.fn(),
    assignOrphanActivities: vi.fn(),
  },
  errorMessage: (cause: unknown) => String(cause),
}));

import { semesters } from "$lib/semesters.svelte";
import SemesterMenu from "./SemesterMenu.svelte";

beforeEach(() => {
  semesters.semesters = [
    {
      id: 1,
      name: "Spring 2026",
      startDate: null,
      endDate: null,
      activityCount: 3,
    },
  ];
  semesters.selectedId = 1;
  semesters.loaded = true;
  semesters.error = null;
  semesters.orphanCount = 0;
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("SemesterMenu", () => {
  it("closes the Semester menu when Escape is pressed", async () => {
    render(SemesterMenu);

    const trigger = screen.getByRole("button", { name: /Spring 2026/ });
    await fireEvent.click(trigger);

    expect(screen.getByRole("listbox")).toBeTruthy();
    expect(trigger.getAttribute("aria-expanded")).toBe("true");

    await fireEvent.keyDown(window, { key: "Escape" });

    expect(screen.queryByRole("listbox")).toBeNull();
    expect(trigger.getAttribute("aria-expanded")).toBe("false");
  });

  it("renders the Semester migration prompt in non-dismissible mode", async () => {
    semesters.orphanCount = 2;
    render(SemesterMenu);

    expect(
      screen.getByRole("dialog", { name: "Name this semester" }),
    ).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Close" })).toBeNull();

    await fireEvent.click(screen.getByRole("presentation"));
    await fireEvent.keyDown(window, { key: "Escape" });

    expect(
      screen.getByRole("dialog", { name: "Name this semester" }),
    ).toBeTruthy();
  });
});
