import { api, errorMessage, type Semester } from "./api";

class SemesterStore {
  semesters = $state<Semester[]>([]);
  selectedId = $state<number | null>(null);
  loaded = $state(false);
  error = $state<string | null>(null);
  orphanCount = $state(0);

  get selected(): Semester | null {
    return this.semesters.find((semester) => semester.id === this.selectedId) ?? null;
  }

  get label(): string {
    if (!this.loaded) return "Semesters";
    return this.selected?.name ?? "All semesters";
  }

  async load(): Promise<void> {
    try {
      this.error = null;
      const [semesters, saved, orphans] = await Promise.all([
        api.listSemesters(),
        api.getSelectedSemester(),
        api.getOrphanActivityCount(),
      ]);
      this.semesters = semesters;
      this.orphanCount = orphans;
      this.selectedId = resolveSelection(semesters, saved);
      this.loaded = true;
    } catch (error) {
      this.loaded = true;
      this.error = errorMessage(error);
    }
  }

  async select(id: number | null): Promise<void> {
    this.selectedId = id;
    try {
      await api.setSelectedSemester(id);
    } catch (error) {
      this.error = errorMessage(error);
    }
  }

  async refresh(): Promise<void> {
    try {
      const semesters = await api.listSemesters();
      this.semesters = semesters;
      if (
        this.selectedId !== null &&
        !semesters.some((semester) => semester.id === this.selectedId)
      ) {
        this.selectedId = semesters[0]?.id ?? null;
      }
    } catch (error) {
      this.error = errorMessage(error);
    }
  }

  async assignOrphans(name: string): Promise<void> {
    const semester = await api.assignOrphanActivities(name);
    this.orphanCount = 0;
    await this.load();
    await this.select(semester.id);
  }
}

function resolveSelection(
  semesters: Semester[],
  saved: string | null,
): number | null {
  if (saved === "all") return null;
  if (saved) {
    const id = Number(saved);
    if (semesters.some((semester) => semester.id === id)) return id;
  }
  return semesters[0]?.id ?? null;
}

export const semesters = new SemesterStore();
