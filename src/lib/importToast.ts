import type { ImportSummary } from "./api";

export function formatImportToast(summary: ImportSummary): string {
  const parts: string[] = [];
  if (summary.added > 0) {
    parts.push(
      `Added ${summary.added} ${summary.added === 1 ? "photo" : "photos"}`,
    );
  }
  if (summary.duplicatesSkipped > 0) {
    parts.push(`${summary.duplicatesSkipped} already in Vault`);
  }
  if (summary.nonImagesSkipped > 0) {
    parts.push(
      `${summary.nonImagesSkipped} ${
        summary.nonImagesSkipped === 1 ? "non-image file" : "non-image files"
      } skipped`,
    );
  }
  return parts.length > 0 ? parts.join(" · ") : "No supported photos found";
}

export function formatTrashedOriginalsToast(count: number): string {
  return `Moved ${count} ${count === 1 ? "original" : "originals"} to Trash`;
}
