import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Student } from "$lib/api";

const mocks = vi.hoisted(() => ({
  listStudents: vi.fn(),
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
      listStudents: mocks.listStudents,
    },
  };
});

import StudentsPage from "./+page.svelte";

const students: Student[] = [
  { id: 1, name: "Maya Lin", active: true, picturePath: null },
  { id: 2, name: "Noah Park", active: true, picturePath: null },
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

    const searchInput = (await screen.findByPlaceholderText(
      "Search by name",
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
});
