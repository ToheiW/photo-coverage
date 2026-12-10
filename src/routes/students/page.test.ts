import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Student } from "$lib/api";

const mocks = vi.hoisted(() => ({
  listStudents: vi.fn(),
  createStudent: vi.fn(),
  updateStudent: vi.fn(),
}));

vi.mock("$lib/dragDrop", () => ({
  onFileDrop: () => () => {},
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
}));

vi.mock("$lib/api", async () => {
  const actual = await vi.importActual<typeof import("$lib/api")>("$lib/api");
  return {
    ...actual,
    api: {
      ...actual.api,
      listStudents: mocks.listStudents,
      createStudent: mocks.createStudent,
      updateStudent: mocks.updateStudent,
    },
  };
});

import StudentsPage from "./+page.svelte";

const students: Student[] = [
  { id: 1, name: "Maya Lin", active: true, picturePath: null },
  { id: 2, name: "Noah Park", active: true, picturePath: null },
  { id: 3, name: "Aaron Cho", active: false, picturePath: null },
];

beforeEach(() => {
  vi.clearAllMocks();
  mocks.listStudents.mockResolvedValue(students);
});

afterEach(() => {
  cleanup();
});

describe("Students page keyboard shortcuts", () => {
  it("ignores ⌘N and ⌘F while a dialog is open and handles them once closed", async () => {
    render(StudentsPage);

    const searchInput = (await screen.findByLabelText(
      "Search students by name",
    )) as HTMLInputElement;

    const dialog = document.createElement("div");
    dialog.setAttribute("role", "dialog");
    document.body.appendChild(dialog);
    try {
      await fireEvent.keyDown(window, { key: "f", metaKey: true });
      expect(document.activeElement).not.toBe(searchInput);

      await fireEvent.keyDown(window, { key: "n", metaKey: true });
      expect(screen.queryByText("New student", { selector: "h2" })).toBeNull();
    } finally {
      dialog.remove();
    }

    await fireEvent.keyDown(window, { key: "f", metaKey: true });
    expect(document.activeElement).toBe(searchInput);

    await fireEvent.keyDown(window, { key: "n", metaKey: true });
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("does not intercept ⌘F when the search input is unmounted", async () => {
    mocks.listStudents.mockResolvedValue([]);
    render(StudentsPage);

    await screen.findByText("No students yet.");

    const event = new KeyboardEvent("keydown", {
      key: "f",
      metaKey: true,
      cancelable: true,
    });
    window.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
  });
});

describe("Students page loading, error, and cross-semester states", () => {
  it("does not flash 0 active of 0 while loading and announces loading status", async () => {
    let resolveLoad!: (rows: Student[]) => void;
    mocks.listStudents.mockReturnValue(
      new Promise<Student[]>((resolve) => {
        resolveLoad = resolve;
      }),
    );

    render(StudentsPage);

    expect(screen.queryByText(/0 active of 0/)).toBeNull();
    expect(screen.getByText(/Shared across all semesters/)).toBeTruthy();
    expect(screen.getByRole("status").textContent).toContain(
      "Loading students…",
    );

    resolveLoad(students);
    await screen.findByText("2 active of 3");
  });

  it("renders an alert error state with Retry instead of empty state when load fails", async () => {
    mocks.listStudents.mockRejectedValueOnce(new Error("Vault is locked"));

    render(StudentsPage);

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Vault is locked");
    expect(screen.queryByText("No students yet.")).toBeNull();
    expect(screen.queryByText(/0 active of 0/)).toBeNull();

    mocks.listStudents.mockResolvedValueOnce(students);
    await fireEvent.click(within(alert).getByRole("button", { name: "Retry" }));

    await screen.findByText("Maya Lin");
    expect(mocks.listStudents).toHaveBeenCalledTimes(2);
  });
});

describe("Students page ordering, filtering, and search", () => {
  it("keeps active students ahead of inactive students and filters by status", async () => {
    render(StudentsPage);

    await screen.findByText("Maya Lin");

    const namesInOrder = () =>
      screen
        .getAllByRole("link")
        .map((link) => link.querySelector(".name")?.textContent?.trim());

    expect(namesInOrder()).toEqual(["Maya Lin", "Noah Park", "Aaron Cho"]);

    const avatars = document.querySelectorAll(".avatar");
    expect(avatars.length).toBe(3);
    for (const avatar of avatars) {
      expect(avatar.getAttribute("aria-hidden")).toBe("true");
    }

    await fireEvent.click(screen.getByRole("button", { name: /^Inactive/ }));
    expect(namesInOrder()).toEqual(["Aaron Cho"]);
    expect(screen.getByText("Showing 1 of 3 students")).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: /^Active/ }));
    expect(namesInOrder()).toEqual(["Maya Lin", "Noah Park"]);
    expect(screen.getByText("Showing 2 of 3 students")).toBeTruthy();
  });

  it("offers Clear search on empty search results and refocuses the search input", async () => {
    render(StudentsPage);

    const searchInput = (await screen.findByLabelText(
      "Search students by name",
    )) as HTMLInputElement;

    expect(document.querySelector(".search-kbd")).not.toBeNull();

    await fireEvent.input(searchInput, { target: { value: "Zara" } });

    expect(document.querySelector(".search-kbd")).toBeNull();
    expect(screen.getByText("No students match “Zara”.")).toBeTruthy();
    expect(screen.getByText("Showing 0 of 3 students")).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: "Clear search" }));

    expect(searchInput.value).toBe("");
    expect(document.querySelector(".search-kbd")).not.toBeNull();
    expect(document.activeElement).toBe(searchInput);
    expect(screen.getByText("Maya Lin")).toBeTruthy();
  });
});

describe("Students page creation and StudentForm validation", () => {
  it("validates empty name, warns on duplicates, and guards dirty dismissal", async () => {
    render(StudentsPage);
    await screen.findByText("Maya Lin");

    await fireEvent.click(screen.getByRole("button", { name: /New student/ }));
    const dialog = screen.getByRole("dialog");

    const fieldset = dialog.querySelector("fieldset");
    expect(fieldset?.querySelector("legend")?.textContent?.trim()).toBe(
      "Picture",
    );

    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Add student" }),
    );
    const nameInput = within(dialog).getByLabelText("Name") as HTMLInputElement;
    expect(nameInput.getAttribute("aria-invalid")).toBe("true");
    expect(document.activeElement).toBe(nameInput);
    expect(within(dialog).getByRole("alert").textContent).toContain(
      "Give the student a name.",
    );

    await fireEvent.input(nameInput, { target: { value: "maya lin" } });
    expect(nameInput.getAttribute("aria-invalid")).toBeNull();
    expect(
      within(dialog).getByText(/already exists — you can still add this one/),
    ).toBeTruthy();

    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Cancel" }),
    );
    expect(within(dialog).getByText("Discard unsaved changes?")).toBeTruthy();

    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Keep editing" }),
    );
    expect(within(dialog).queryByText("Discard unsaved changes?")).toBeNull();

    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Cancel" }),
    );
    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Discard changes" }),
    );
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("supports Add & add another and shows a filter-aware confirmation notice", async () => {
    const addedFirst: Student = {
      id: 4,
      name: "Priya Rao",
      active: true,
      picturePath: null,
    };
    const addedSecond: Student = {
      id: 5,
      name: "Leo Chen",
      active: true,
      picturePath: null,
    };
    mocks.createStudent
      .mockResolvedValueOnce(addedFirst)
      .mockResolvedValueOnce(addedSecond);
    mocks.listStudents
      .mockResolvedValueOnce(students)
      .mockResolvedValueOnce([...students, addedFirst])
      .mockResolvedValueOnce([...students, addedFirst, addedSecond]);

    render(StudentsPage);
    const searchInput = (await screen.findByLabelText(
      "Search students by name",
    )) as HTMLInputElement;

    await fireEvent.input(searchInput, { target: { value: "Maya" } });
    await fireEvent.click(screen.getByRole("button", { name: /New student/ }));
    const dialog = screen.getByRole("dialog");
    const nameInput = within(dialog).getByLabelText("Name") as HTMLInputElement;

    await fireEvent.input(nameInput, { target: { value: "Priya Rao" } });
    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Add & add another" }),
    );

    await waitFor(() => {
      expect(within(dialog).getByText("Added Priya Rao.")).toBeTruthy();
    });
    expect(nameInput.value).toBe("");
    expect(document.activeElement).toBe(nameInput);

    await fireEvent.input(nameInput, { target: { value: "Leo Chen" } });
    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Add student" }),
    );

    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    const notice = await screen.findByText(
      "Added Leo Chen (hidden by current filter).",
    );
    expect(notice).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: "Show all students" }),
    );
    expect(searchInput.value).toBe("");
    await screen.findByText("Leo Chen");
  });
});
