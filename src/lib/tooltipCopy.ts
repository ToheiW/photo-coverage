export const READY_TOOLTIP =
  "Exactly two activities from different Categories, with two or three selected photos in each.";

export const REPORT_CATEGORY_TOOLTIP =
  "A Ready report uses activities from two different Categories.";

export const NO_REPORT_CATEGORY_TOOLTIP =
  "Uncategorised activities do not appear in Reports. Choose a Category to include it.";

const MAX_VISIBLE_NAMES = 8;

export function formatStudentListTooltip(
  label: string,
  names: string[],
): string | null {
  if (names.length === 0) return null;
  if (names.length <= MAX_VISIBLE_NAMES) {
    return `${label}: ${names.join(", ")}`;
  }
  const shown = names.slice(0, MAX_VISIBLE_NAMES).join(", ");
  const extra = names.length - MAX_VISIBLE_NAMES;
  return `${label}: ${shown} +${extra} more`;
}
