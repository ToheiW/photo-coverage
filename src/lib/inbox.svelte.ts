import { api, errorMessage, type InboxItem, type TriageOutcome } from "./api";
import { formatImportToast, formatTrashedOriginalsToast } from "./importToast";

export interface InboxImportToast {
  message: string;
  verifiedOriginals: string[];
}

class InboxStore {
  items = $state<InboxItem[]>([]);
  loading = $state(false);
  importing = $state(false);
  trashingOriginals = $state(false);
  error = $state("");
  importToast = $state<InboxImportToast | null>(null);

  count = $derived(this.items.length);

  async load(): Promise<void> {
    this.loading = this.items.length === 0;
    this.error = "";
    try {
      this.items = await api.listInbox();
    } catch (cause) {
      this.error = errorMessage(cause);
    } finally {
      this.loading = false;
    }
  }

  async importPaths(paths: string[]): Promise<void> {
    if (paths.length === 0) return;
    this.importing = true;
    this.error = "";
    try {
      const summary = await api.importToInbox(paths);
      this.items = await api.listInbox();
      this.importToast = {
        message: formatImportToast(summary),
        verifiedOriginals: summary.verifiedOriginals,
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
      this.items = await api.listInbox();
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
      this.items = await api.listInbox();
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
      this.items = await api.listInbox();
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
    this.items = [];
    this.loading = false;
    this.importing = false;
    this.trashingOriginals = false;
    this.error = "";
    this.importToast = null;
  }
}

export const inbox = new InboxStore();
