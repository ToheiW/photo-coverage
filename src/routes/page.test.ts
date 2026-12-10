import { cleanup, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ActivitySummary, Student } from "$lib/api";

const mocks = vi.hoisted(() => ({
  goto: vi.fn(),
  getLastActivityId: vi.fn<() => Promise<number | null>>(),
  listActivities: vi.fn<(semesterId?: number | null) => Promise<ActivitySummary[]>>(),
  listStudents: vi.fn<() => Promise<Student[]>>(),
}));

vi.mock("$app/navigation", () => ({
  goto: mocks.goto,
}));

vi.mock("$lib/api", async () => {
  const actual = await vi.importActual<typeof import("$lib/api")>("$lib/api");
  return {
    ...actual,
    api: {
      ...actual.api,
      getLastActivityId: mocks.getLastActivityId,
      listActivities: mocks.listActivities,
      listStudents: mocks.listStudents,
    },
  };
});

import {
  consumeLaunchActivityId,
  resetLaunchPrompt,
} from "$lib/launchPrompt";
import StartPage from "./+page.svelte";

function makeActivity(id: number, name: string): ActivitySummary {
  return {
    id,
    name,
    description: null,
    picturePath: null,
    date: "2026-03-10",
    semesterId: 1,
    semesterName: "Spring 2026",
    categoryId: null,
    categoryName: null,
    rosterCount: 10,
    photographedCount: 5,
    missingStudents: [],
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  resetLaunchPrompt();
  mocks.goto.mockResolvedValue(undefined);
  mocks.getLastActivityId.mockResolvedValue(null);
  mocks.listActivities.mockResolvedValue([]);
  mocks.listStudents.mockResolvedValue([]);
});

afterEach(() => {
  cleanup();
});

describe("Start page", () => {
  it("redirects to /activities and queues last_activity_id when activities exist on launch", async () => {
    mocks.listActivities.mockResolvedValue([makeActivity(42, "Sports Day")]);
    mocks.getLastActivityId.mockResolvedValue(42);

    render(StartPage);

    await waitFor(() => {
      expect(mocks.goto).toHaveBeenCalledWith("/activities", {
        replaceState: true,
      });
    });
    expect(mocks.goto).toHaveBeenCalledTimes(1);
    expect(mocks.listActivities).toHaveBeenCalledWith(null);
    expect(consumeLaunchActivityId()).toBe(42);
  });

  it("stays on / and renders the welcome screen when zero activities exist", async () => {
    mocks.listActivities.mockResolvedValue([]);
    mocks.getLastActivityId.mockResolvedValue(42);

    render(StartPage);

    await screen.findByText("Know who you still need photos of.");
    expect(mocks.goto).not.toHaveBeenCalled();
    expect(consumeLaunchActivityId()).toBeNull();

    // Even if an activity is created later and / is visited again, launch is already spent
    cleanup();
    mocks.listActivities.mockResolvedValue([makeActivity(99, "Late Activity")]);
    render(StartPage);
    await waitFor(() => {
      expect(mocks.goto).toHaveBeenCalledWith("/activities", {
        replaceState: true,
      });
    });
    expect(consumeLaunchActivityId()).toBeNull();
  });

  it("does not queue another launch toast on a second mount in the same session", async () => {
    mocks.listActivities.mockResolvedValue([makeActivity(42, "Sports Day")]);
    mocks.getLastActivityId.mockResolvedValue(42);

    render(StartPage);
    await waitFor(() => {
      expect(mocks.goto).toHaveBeenCalledWith("/activities", {
        replaceState: true,
      });
    });
    expect(consumeLaunchActivityId()).toBe(42);

    cleanup();
    mocks.goto.mockClear();

    render(StartPage);
    await waitFor(() => {
      expect(mocks.goto).toHaveBeenCalledWith("/activities", {
        replaceState: true,
      });
    });
    expect(consumeLaunchActivityId()).toBeNull();
  });

  it("still redirects to /activities with no queued toast when getLastActivityId returns null or rejects", async () => {
    mocks.listActivities.mockResolvedValue([makeActivity(7, "Art Show")]);
    mocks.getLastActivityId.mockResolvedValue(null);

    render(StartPage);
    await waitFor(() => {
      expect(mocks.goto).toHaveBeenCalledWith("/activities", {
        replaceState: true,
      });
    });
    expect(consumeLaunchActivityId()).toBeNull();

    cleanup();
    resetLaunchPrompt();
    mocks.goto.mockClear();
    mocks.getLastActivityId.mockRejectedValue(new Error("settings read failed"));

    render(StartPage);
    await waitFor(() => {
      expect(mocks.goto).toHaveBeenCalledWith("/activities", {
        replaceState: true,
      });
    });
    expect(consumeLaunchActivityId()).toBeNull();
  });

  it("shows Vault-accurate copy, prioritizes Add student when 0 students exist, and flips primary to New activity once students exist", async () => {
    mocks.listActivities.mockResolvedValue([]);
    mocks.listStudents.mockResolvedValue([]);

    render(StartPage);

    await screen.findByText("Know who you still need photos of.");
    expect(
      screen.getByText(/copied safely into your Vault/i),
    ).toBeTruthy();
    expect(screen.queryByText(/wherever they already live/i)).toBeNull();
    expect(screen.getByRole("link", { name: "Open Inbox" })).toBeTruthy();

    const addStudentBtn = screen.getByRole("button", { name: "Add student" });
    const newActivityBtn = screen.getByRole("button", { name: "New activity" });
    expect(addStudentBtn.classList.contains("primary")).toBe(true);
    expect(newActivityBtn.classList.contains("primary")).toBe(false);

    cleanup();
    mocks.listStudents.mockResolvedValue([
      { id: 1, name: "Ada", picturePath: null, active: true },
    ]);

    render(StartPage);
    await screen.findByText("1 student ready.");
    expect(
      screen.getByRole("button", { name: "Add student" }).classList.contains("primary"),
    ).toBe(false);
    expect(
      screen.getByRole("button", { name: "New activity" }).classList.contains("primary"),
    ).toBe(true);
  });

  it("renders a dedicated error state with Retry when boot fails", async () => {
    mocks.listActivities.mockRejectedValueOnce(new Error("Vault busy"));

    render(StartPage);

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Vault busy");
    expect(screen.queryByText("Add your students")).toBeNull();

    mocks.listActivities.mockResolvedValueOnce([]);
    mocks.listStudents.mockResolvedValueOnce([]);
    const retryBtn = screen.getByRole("button", { name: "Retry" });
    retryBtn.click();

    expect(
      await screen.findByText("Know who you still need photos of."),
    ).toBeTruthy();
  });
});
