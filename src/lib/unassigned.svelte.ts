import {
  api,
  errorMessage,
  type ExportOutcome,
  type UnassignedPhoto,
} from "./api";

class UnassignedStore {
  photos = $state<UnassignedPhoto[]>([]);
  loading = $state(false);
  error = $state("");

  count = $derived(this.photos.length);

  async load(): Promise<void> {
    this.loading = this.photos.length === 0;
    this.error = "";
    try {
      this.photos = await api.listUnassignedPhotos();
    } catch (cause) {
      this.error = errorMessage(cause);
    } finally {
      this.loading = false;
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
      this.photos = await api.listUnassignedPhotos();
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
      this.photos = await api.listUnassignedPhotos();
      return trashed;
    } catch (cause) {
      this.error = errorMessage(cause);
      return null;
    }
  }

  reset() {
    this.photos = [];
    this.loading = false;
    this.error = "";
  }
}

export const unassigned = new UnassignedStore();
