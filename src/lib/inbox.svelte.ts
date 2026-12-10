import { api, errorMessage, type InboxItem, type TriageOutcome } from "./api";
import { formatImportToast, formatTrashedOriginalsToast } from "./importToast";

export interface InboxImportToast {
  message: string;
  verifiedOriginals: string[];
}

class InboxStore {
  items = $state<InboxItem[]>([]);
  loading = $state(false);
  hasLoaded = $state(false);
  importing = $state(false);
  trashingOriginals = $state(false);
  error = $state("");
  importToast = $state<InboxImportToast | null>(null);

  private loadGeneration = 0;

  count = $derived(this.items.length);

  async load(): Promise<void> {
    const gen = ++this.loadGeneration;
    this.loading = !this.hasLoaded;
    this.error = "";
    try {
      const next = await api.listInbox();
      if (gen !== this.loadGeneration) return;
      this.items = next;
      this.hasLoaded = true;
    } catch (cause) {
      if (gen !== this.loadGeneration) return;
      this.error = errorMessage(cause);
    } finally {
      if (gen === this.loadGeneration) {
        this.loading = false;
      }
    }
  }

  async importPaths(paths: string[]): Promise<void> {
    if (paths.length === 0) return;
    this.importing = true;
    this.error = "";
    try {
      const summary = await api.importToInbox(paths);
      const gen = ++this.loadGeneration;
      const next = await api.listInbox();
      if (gen === this.loadGeneration) {
        this.items = next;
        this.hasLoaded = true;
      }
      const existingOriginals = this.importToast?.verifiedOriginals ?? [];
      const mergedOriginals = Array.from(
        new Set([...existingOriginals, ...summary.verifiedOriginals]),
      );
      this.importToast = {
        message: formatImportToast(summary),
        verifiedOriginals: mergedOriginals,
      };
    } catch (cause) {
      this.error = errorMessage(cause);
    } finally {
      this.importing = false;
    }
  }

  async trashOriginals(): Promise<void> {
    const originals = this.importToast?.verifiedOriginals ?? [];
    if (originals.length === 0 || this.trashingOriginals) return;
    this.trashingOriginals = true;
    this.error = "";
    try {
      const count = await api.trashImportOriginals(originals);
      this.importToast = {
        message: formatTrashedOriginalsToast(count),
        verifiedOriginals: [],
      };
    } catch (cause) {
      this.error = errorMessage(cause);
    } finally {
      this.trashingOriginals = false;
    }
  }

  async triageToActivity(
    relativePaths: string[],
    activityId: number,
  ): Promise<TriageOutcome | null> {
    if (relativePaths.length === 0) return null;
    this.error = "";
    try {
      const outcome = await api.triageInboxToActivity(relativePaths, activityId);
      const gen = ++this.loadGeneration;
      const next = await api.listInbox();
      if (gen === this.loadGeneration) {
        this.items = next;
        this.hasLoaded = true;
      }
      return outcome;
    } catch (cause) {
      this.error = errorMessage(cause);
      return null;
    }
  }

  async triageToUnassigned(
    relativePaths: string[],
  ): Promise<TriageOutcome | null> {
    if (relativePaths.length === 0) return null;
    this.error = "";
    try {
      const outcome = await api.triageInboxToUnassigned(relativePaths);
      const gen = ++this.loadGeneration;
      const next = await api.listInbox();
      if (gen === this.loadGeneration) {
        this.items = next;
        this.hasLoaded = true;
      }
      return outcome;
    } catch (cause) {
      this.error = errorMessage(cause);
      return null;
    }
  }

  async trashItems(relativePaths: string[]): Promise<boolean> {
    if (relativePaths.length === 0) return false;
    this.error = "";
    try {
      await api.trashInboxItems(relativePaths);
      const gen = ++this.loadGeneration;
      const next = await api.listInbox();
      if (gen === this.loadGeneration) {
        this.items = next;
        this.hasLoaded = true;
      }
      return true;
    } catch (cause) {
      this.error = errorMessage(cause);
      return false;
    }
  }

  dismissToast() {
    this.importToast = null;
  }

  dismissError() {
    this.error = "";
  }

  reset() {
    this.loadGeneration += 1;
    this.items = [];
    this.loading = false;
    this.hasLoaded = false;
    this.importing = false;
    this.trashingOriginals = false;
    this.error = "";
    this.importToast = null;
  }
}

export const inbox = new InboxStore();
