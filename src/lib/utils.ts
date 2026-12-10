import type { ActivitySummary, Photo } from "./api";

export function missingCount(activity: ActivitySummary): number {
  return Math.max(0, activity.rosterCount - activity.photographedCount);
}

/** Mirrors the coverage predicate: a roster row with a positive count is photographed. */
export function isPhotographed(photoCount: number): boolean {
  return photoCount > 0;
}

/** The children tagged on a photo, derived from the provenance map so the
 * ids and their sources cannot disagree. */
export function taggedStudentIds(photo: Photo): number[] {
  return Object.keys(photo.tagSources).map(Number);
}

/** Names of the students tagged on a photo, ordered by the provided roster or
 * student list. */
export function taggedNames(
  photo: Photo,
  people: ReadonlyArray<
    { id: number; name: string } | { studentId: number; name: string }
  >,
): string[] {
  const ids = new Set(taggedStudentIds(photo));
  return people
    .filter((entry) =>
      ids.has("studentId" in entry ? entry.studentId : entry.id),
    )
    .map((entry) => entry.name);
}

export function formatDate(iso: string): string {
  const [year, month, day] = iso.split("-").map(Number);
  if (!year || !month || !day) return iso;
  return new Date(year, month - 1, day).toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

export function todayIso(): string {
  const now = new Date();
  const month = String(now.getMonth() + 1).padStart(2, "0");
  const day = String(now.getDate()).padStart(2, "0");
  return `${now.getFullYear()}-${month}-${day}`;
}

const graphemeSegmenter =
  typeof Intl !== "undefined" && "Segmenter" in Intl
    ? new Intl.Segmenter(undefined, { granularity: "grapheme" })
    : null;

function firstGrapheme(text: string): string {
  if (!text) return "";
  if (graphemeSegmenter) {
    for (const { segment } of graphemeSegmenter.segment(text)) {
      return segment;
    }
  }
  return Array.from(text)[0] ?? "";
}

export function initials(name: string): string {
  return name
    .trim()
    .split(/\s+/)
    .filter(Boolean)
    .map((part) => firstGrapheme(part).toLocaleUpperCase())
    .slice(0, 2)
    .join("");
}

/** True when keyboard input is going into a field, so single-key shortcuts
 * should stay out of the way. */
export function isTypingTarget(target: EventTarget | null): boolean {
  const element = target as HTMLElement | null;
  if (!element) return false;
  return (
    element.tagName === "INPUT" ||
    element.tagName === "TEXTAREA" ||
    element.tagName === "SELECT" ||
    element.isContentEditable
  );
}
