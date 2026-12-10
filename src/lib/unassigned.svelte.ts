import {
  api,
  errorMessage,
  type ExportOutcome,
  type UnassignedPhoto,
} from "./api";

class UnassignedStore {
  photos = $state<UnassignedPhoto[]>([]);
  loading = $state(false);
  hasLoaded = $state(false);
  error = $state("");

  private loadGeneration = 0;

  count = $derived(this.photos.length);

  async load(): Promise<void> {
    const gen = ++this.loadGeneration;
    this.loading = !this.hasLoaded;
    this.error = "";
    try {
      const next = await api.listUnassignedPhotos();
      if (gen !== this.loadGeneration) return;
      this.photos = next;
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

  async assignToActivity(
    photoIds: number[],
    activityId: number,
  ): Promise<number | null> {
    if (photoIds.length === 0) return null;
    this.error = "";
    try {
      const assigned = await api.assignPhotosToActivity(photoIds, activityId);
      const gen = ++this.loadGeneration;
      const next = await api.listUnassignedPhotos();
      if (gen === this.loadGeneration) {
        this.photos = next;
        this.hasLoaded = true;
      }
      return assigned;
    } catch (cause) {
      this.error = errorMessage(cause);
      return null;
    }
  }

  async exportPhotos(
    photoIds: number[],
    destination: string,
  ): Promise<ExportOutcome | null> {
    if (photoIds.length === 0) return null;
    this.error = "";
    try {
      return await api.exportPhotos(photoIds, destination);
    } catch (cause) {
      this.error = errorMessage(cause);
      return null;
    }
  }

  async trashPhotos(photoIds: number[]): Promise<number | null> {
    if (photoIds.length === 0) return null;
    this.error = "";
    try {
      const trashed = await api.trashPhotos(photoIds);
      const gen = ++this.loadGeneration;
      const next = await api.listUnassignedPhotos();
      if (gen === this.loadGeneration) {
        this.photos = next;
        this.hasLoaded = true;
      }
      return trashed;
    } catch (cause) {
      this.error = errorMessage(cause);
      return null;
    }
  }

  dismissError() {
    this.error = "";
  }

  reset() {
    this.loadGeneration += 1;
    this.photos = [];
    this.loading = false;
    this.hasLoaded = false;
    this.error = "";
  }
}

export const unassigned = new UnassignedStore();
