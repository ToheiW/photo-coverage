import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { RosterEntry, Student } from "$lib/api";

const { listStudents, setRoster } = vi.hoisted(() => ({
  listStudents: vi.fn<() => Promise<Student[]>>(),
  setRoster: vi.fn<(activityId: number, studentIds: number[]) => Promise<void>>(),
}));

vi.mock("$lib/api", async (importOriginal) => {
  const actual = await importOriginal<typeof import("$lib/api")>();
  return {
    ...actual,
    api: {
      ...actual.api,
      listStudents,
      setRoster,
    },
  };
});

import RosterEditor from "./RosterEditor.svelte";

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

function makeStudent(
  id: number,
  name: string,
  overrides: Partial<Student> = {},
): Student {
  return {
    id,
    name,
    picturePath: null,
    active: true,
    ...overrides,
  };
}

function makeRosterEntry(
  studentId: number,
  name: string,
  overrides: Partial<RosterEntry> = {},
): RosterEntry {
  return {
    studentId,
    name,
    picturePath: null,
    active: true,
    photoCount: 0,
    faceTagCount: 0,
    ...overrides,
  };
}

describe("RosterEditor", () => {
  it("filters visible students by name case-insensitively without altering hidden selections and saves total selection", async () => {
    listStudents.mockResolvedValue([
      makeStudent(1, "Ada Lovelace"),
      makeStudent(2, "Ben Carter"),
      makeStudent(3, "Chloe Adams"),
    ]);
    setRoster.mockResolvedValue();

    const onsaved = vi.fn();
    render(RosterEditor, {
      activityId: 42,
      roster: [makeRosterEntry(1, "Ada Lovelace")],
      onclose: vi.fn(),
      onsaved,
    });

    await screen.findByText("Ada Lovelace");
    expect(screen.getByText("1 selected")).toBeTruthy();

    const search = screen.getByRole("searchbox", { name: /search students/i });
    await fireEvent.input(search, { target: { value: "ben" } });

    expect(screen.getByText("Ben Carter")).toBeTruthy();
    expect(screen.queryByText("Ada Lovelace")).toBeNull();
    expect(screen.queryByText("Chloe Adams")).toBeNull();
    expect(screen.getByText("1 selected")).toBeTruthy();

    // Check Ben while Ada is hidden by search
    await fireEvent.click(screen.getByRole("checkbox", { name: /Ben Carter/ }));
    expect(screen.getByText("2 selected")).toBeTruthy();

    // Search with no matches shows feedback without losing selections
    await fireEvent.input(search, { target: { value: "zzz" } });
    expect(screen.queryByText("Ben Carter")).toBeNull();
    expect(screen.getByText(/no students match/i)).toBeTruthy();
    expect(screen.getByText("2 selected")).toBeTruthy();

    // Save while filter is active still persists both hidden and visible selections
    await fireEvent.click(screen.getByRole("button", { name: "Save roster" }));
    await waitFor(() => {
      expect(setRoster).toHaveBeenCalledWith(42, [1, 2]);
      expect(onsaved).toHaveBeenCalledTimes(1);
    });
  });

  it("Select all active adds every active student while preserving an inactive roster member", async () => {
    listStudents.mockResolvedValue([
      makeStudent(1, "Ada Lovelace", { active: true }),
      makeStudent(2, "Ben Carter", { active: true }),
      makeStudent(3, "Chloe Adams", { active: true }),
      makeStudent(4, "Dan Old", { active: false }),
      makeStudent(5, "Eli Former", { active: false }),
    ]);
    setRoster.mockResolvedValue();

    render(RosterEditor, {
      activityId: 7,
      roster: [
        makeRosterEntry(1, "Ada Lovelace", { active: true }),
        makeRosterEntry(4, "Dan Old", { active: false, photoCount: 3 }),
      ],
      onclose: vi.fn(),
      onsaved: vi.fn(),
    });

    await screen.findByText("Dan Old");
    expect(screen.queryByText("Eli Former")).toBeNull();
    expect(screen.getByText("2 selected")).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: "Select all active" }),
    );

    expect(screen.getByText("4 selected")).toBeTruthy();
    expect(
      (screen.getByRole("checkbox", { name: /Ada Lovelace/ }) as HTMLInputElement)
        .checked,
    ).toBe(true);
    expect(
      (screen.getByRole("checkbox", { name: /Ben Carter/ }) as HTMLInputElement)
        .checked,
    ).toBe(true);
    expect(
      (screen.getByRole("checkbox", { name: /Chloe Adams/ }) as HTMLInputElement)
        .checked,
    ).toBe(true);
    expect(
      (screen.getByRole("checkbox", { name: /Dan Old/ }) as HTMLInputElement)
        .checked,
    ).toBe(true);

    await fireEvent.click(screen.getByRole("button", { name: "Save roster" }));
    await waitFor(() => {
      expect(setRoster).toHaveBeenCalledTimes(1);
      const [activityId, savedIds] = setRoster.mock.calls[0];
      expect(activityId).toBe(7);
      expect([...savedIds].sort((a, b) => a - b)).toEqual([1, 2, 3, 4]);
    });
  });

  it("Clear unchecks all students including hidden and inactive ones and saves empty roster", async () => {
    listStudents.mockResolvedValue([
      makeStudent(1, "Ada Lovelace", { active: true }),
      makeStudent(2, "Ben Carter", { active: true }),
      makeStudent(3, "Dan Old", { active: false }),
    ]);
    setRoster.mockResolvedValue();

    render(RosterEditor, {
      activityId: 9,
      roster: [
        makeRosterEntry(1, "Ada Lovelace", { active: true }),
        makeRosterEntry(3, "Dan Old", { active: false }),
      ],
      onclose: vi.fn(),
      onsaved: vi.fn(),
    });

    await screen.findByText("Ada Lovelace");
    expect(screen.getByText("2 selected")).toBeTruthy();

    // Filter so Ada and Dan are hidden
    const search = screen.getByRole("searchbox", { name: /search students/i });
    await fireEvent.input(search, { target: { value: "ben" } });

    const clearButton = screen.getByRole("button", { name: "Clear" });
    await fireEvent.click(clearButton);

    expect(screen.getByText("0 selected")).toBeTruthy();
    expect((clearButton as HTMLButtonElement).disabled).toBe(true);

    // Clear search to confirm every checkbox is unchecked
    await fireEvent.input(search, { target: { value: "" } });
    for (const name of [/Ada Lovelace/, /Ben Carter/, /Dan Old/]) {
      expect(
        (screen.getByRole("checkbox", { name }) as HTMLInputElement).checked,
      ).toBe(false);
    }

    await fireEvent.click(screen.getByRole("button", { name: "Save roster" }));
    await waitFor(() => {
      expect(setRoster).toHaveBeenCalledWith(9, []);
    });
  });

  it("shows existing photo counts, warns before removing students with counts, and offers Undo clear", async () => {
    listStudents.mockResolvedValue([
      makeStudent(1, "Ada Lovelace", { active: true }),
      makeStudent(2, "Ben Carter", { active: true }),
    ]);

    render(RosterEditor, {
      activityId: 12,
      roster: [
        makeRosterEntry(1, "Ada Lovelace", { photoCount: 3 }),
        makeRosterEntry(2, "Ben Carter", { photoCount: 0 }),
      ],
      onclose: vi.fn(),
      onsaved: vi.fn(),
    });

    await screen.findByText("Ada Lovelace");
    expect(screen.getByText("3 photos")).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: "Clear" }));
    expect(screen.getByText("0 selected")).toBeTruthy();
    expect(
      screen.getByRole("status").textContent,
    ).toContain("Ada Lovelace (3 photos)");

    await fireEvent.click(screen.getByRole("button", { name: "Undo clear" }));
    expect(screen.getByText("2 selected")).toBeTruthy();
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("links to Students when no students exist yet", async () => {
    listStudents.mockResolvedValue([]);

    render(RosterEditor, {
      activityId: 12,
      roster: [],
      onclose: vi.fn(),
      onsaved: vi.fn(),
    });

    const link = await screen.findByRole("link", { name: "Go to Students" });
    expect(link.getAttribute("href")).toBe("/students");
  });
});
