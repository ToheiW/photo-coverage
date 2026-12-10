import { save } from "@tauri-apps/plugin-dialog";
import {
  api,
  errorMessage,
  type ActivityDetail,
  type RosterEntry,
} from "./api";
import { formatImportToast, formatTrashedOriginalsToast } from "./importToast";
import { isPhotographed } from "./utils";

const FACE_POLL_MS = 800;
const ANALYSIS_KICKOFF_MS = 900;

/**
 * Owns the state of one open activity and every operation the activity screen
 * can perform against it. One instance per open activity, constructed by the
 * screen and disposed when the screen goes away.
 */
export class ActivityStore {
  detail = $state<ActivityDetail | null>(null);
  loading = $state(true);
  error = $state("");
  addError = $state("");
  notice = $state("");
  exportNotice = $state("");
  lastExportPath = $state<string | null>(null);
  exportError = $state("");
  importToast = $state("");
  importOriginals = $state<string[]>([]);
  importing = $state(false);
  trashingOriginals = $state(false);
  onlyMissing = $state(false);
  applyingTags = $state(false);
  exporting = $state(false);
  deleting = $state(false);

  #activityId: number;
  #opened = false;
  #disposed = false;
  #loadSeq = 0;
  #kickoffTimer: ReturnType<typeof setTimeout> | null = null;
  #faceTimer: ReturnType<typeof setTimeout> | null = null;
  #countRose: ((studentId: number) => void) | null = null;

  constructor(activityId: number) {
    this.#activityId = activityId;
  }

  get photographed(): number {
    return this.detail
      ? this.detail.roster.filter((row) => isPhotographed(row.photoCount)).length
      : 0;
  }

  get total(): number {
    return this.detail?.roster.length ?? 0;
  }

  get missing(): number {
    return Math.max(0, this.total - this.photographed);
  }

  get missingStudents(): string[] {
    return this.detail
      ? this.detail.roster
          .filter((row) => !isPhotographed(row.photoCount))
          .map((row) => row.name)
      : [];
  }

  get percent(): number {
    return this.total === 0
      ? 0
      : Math.round((this.photographed / this.total) * 100);
  }

  get rows(): RosterEntry[] {
    if (!this.detail) return [];
    return this.onlyMissing
      ? this.detail.roster.filter((row) => !isPhotographed(row.photoCount))
      : this.detail.roster;
  }

  /** Registered by the screen: its pop marker, called when a count rises from zero. */
  onCountRose(hook: (studentId: number) => void): void {
    this.#countRose = hook;
  }

  async open(): Promise<void> {
    this.loading = true;
    await this.load();
  }

  async load(): Promise<void> {
    const seq = ++this.#loadSeq;
    try {
      const data = await api.getActivity(this.#activityId);
      if (this.#disposed || seq !== this.#loadSeq) return;
      this.detail = data;
      this.error = "";
      api.setLastActivityId(this.#activityId).catch(() => {});
      if (!this.#opened) {
        this.#opened = true;
        // Give the grid a moment to fetch its previews before the analyser
        // starts competing for the same CPU and disk. The timer is owned here
        // so disposal can cancel it.
        this.#kickoffTimer = setTimeout(() => {
          this.#kickoffTimer = null;
          void this.beginFaceWork();
        }, ANALYSIS_KICKOFF_MS);
      } else if (data.faces.job.status === "running" && !this.#faceTimer) {
        this.#scheduleFacePoll();
      }
    } catch (cause) {
      if (this.#disposed || seq !== this.#loadSeq) return;
      this.error = errorMessage(cause);
    } finally {
      if (seq === this.#loadSeq) {
        this.loading = false;
      }
    }
  }

  /** The silent variant: used after every child change callback. */
  reload(): void {
    void this.load();
  }

  async setCount(row: RosterEntry, value: number): Promise<void> {
    if (!this.detail) return;
    const before = row.photoCount;
    const count = Math.max(0, Math.floor(Number.isFinite(value) ? value : 0));
    row.photoCount = count;
    if (before === 0 && count > 0) this.#countRose?.(row.studentId);
    try {
      await api.setPhotoCount(this.#activityId, row.studentId, count);
    } catch (cause) {
      this.error = errorMessage(cause);
      this.reload();
    }
  }

  async syncCountsFromTags(): Promise<void> {
    this.applyingTags = true;
    this.notice = "";
    this.error = "";
    try {
      const changed = await api.applyTagCounts(this.#activityId);
      await this.load();
      this.notice =
        changed === 0
          ? "All counts already match or exceed the tagged photos."
          : `Raised ${changed} ${changed === 1 ? "count" : "counts"} from tagged photos.`;
    } catch (cause) {
      this.error = errorMessage(cause);
    } finally {
      this.applyingTags = false;
    }
  }

  async exportCoverage(): Promise<void> {
    if (!this.detail) return;
    this.exportNotice = "";
    this.lastExportPath = null;
    this.exportError = "";
    let destination: string | null;
    try {
      destination = await save({
        title: "Save coverage as CSV",
        defaultPath: `${this.detail.exportName} coverage.csv`,
        filters: [{ name: "CSV", extensions: ["csv"] }],
      });
    } catch (cause) {
      this.exportError = errorMessage(cause);
      return;
    }
    if (typeof destination !== "string") return;

    this.exporting = true;
    try {
      const rows = await api.exportCoverage(this.#activityId, destination);
      this.exportNotice = `Exported coverage for ${rows} ${
        rows === 1 ? "student" : "students"
      }.`;
      this.lastExportPath = destination;
    } catch (cause) {
      this.exportError = errorMessage(cause);
    } finally {
      this.exporting = false;
    }
  }

  dismissExportNotice(): void {
    this.exportNotice = "";
    this.lastExportPath = null;
  }

  async addPhotos(paths: string[]): Promise<void> {
    this.addError = "";
    this.importing = true;
    try {
      const outcome = await api.addPhotos(this.#activityId, paths);
      if (this.detail) this.detail.photos = outcome.photos;
      this.importToast = formatImportToast(outcome);
      this.importOriginals = outcome.verifiedOriginals;
      if (outcome.added > 0) {
        void this.beginFaceWork(true);
      }
    } catch (cause) {
      this.addError = errorMessage(cause);
    } finally {
      this.importing = false;
    }
  }

  dismissImportToast(): void {
    this.importToast = "";
    this.importOriginals = [];
  }

  async trashImportOriginals(): Promise<void> {
    if (this.importOriginals.length === 0 || this.trashingOriginals) return;
    this.trashingOriginals = true;
    this.addError = "";
    try {
      const count = await api.trashImportOriginals(this.importOriginals);
      this.importOriginals = [];
      this.importToast = formatTrashedOriginalsToast(count);
    } catch (cause) {
      this.addError = errorMessage(cause);
    } finally {
      this.trashingOriginals = false;
    }
  }

  async beginFaceWork(force = false): Promise<void> {
    if (this.#disposed) return;
    if (!this.detail || this.detail.faces.job.consentedChildren === 0) return;
    const job = this.detail.faces.job;
    if (job.status === "running") {
      this.#scheduleFacePoll();
      return;
    }
    // Trust the derived job payload per ADR 0006; addPhotos() passes force = true
    // when new photos arrive so analysis starts immediately without reloading.
    if (!force && job.status === "done" && job.analysed >= job.total) {
      return;
    }
    try {
      const updated = await api.startFaceAnalysis(this.#activityId);
      if (this.#disposed || !this.detail) return;
      this.detail.faces.job = updated;
      if (updated.status === "running") this.#scheduleFacePoll();
    } catch (cause) {
      if (this.#disposed) return;
      this.error = errorMessage(cause);
    }
  }

  /** Deletes the activity and reports success; routing back stays with the screen. */
  async delete(): Promise<boolean> {
    if (!this.detail) return false;
    this.deleting = true;
    this.error = "";
    try {
      await api.deleteActivity(this.#activityId);
      return true;
    } catch (cause) {
      this.error = errorMessage(cause);
      this.deleting = false;
      return false;
    }
  }

  /**
   * Stops observing: cancels the pending kickoff and polling. A job that is
   * already running keeps running; the next open picks it up again.
   */
  dispose(): void {
    this.#disposed = true;
    if (this.#kickoffTimer) clearTimeout(this.#kickoffTimer);
    this.#kickoffTimer = null;
    if (this.#faceTimer) clearTimeout(this.#faceTimer);
    this.#faceTimer = null;
  }

  #scheduleFacePoll(): void {
    if (this.#disposed) return;
    if (this.#faceTimer) clearTimeout(this.#faceTimer);
    this.#faceTimer = setTimeout(() => void this.#pollFaces(), FACE_POLL_MS);
  }

  async #pollFaces(): Promise<void> {
    if (this.#disposed || !this.detail) return;
    try {
      const faces = await api.getFaceActivity(this.#activityId);
      if (this.#disposed || !this.detail) return;
      this.detail.faces = faces;
      if (faces.job.status === "running") {
        this.#scheduleFacePoll();
      } else {
        await this.load();
      }
    } catch {
      // The next reload or visit will pick the job up again.
    }
  }
}
