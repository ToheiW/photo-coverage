export const FOCUSABLE_SELECTOR = [
  "a[href]",
  "button:not([disabled])",
  "input:not([disabled]):not([type='hidden'])",
  "select:not([disabled])",
  "textarea:not([disabled])",
  "[tabindex]:not([tabindex='-1'])",
].join(", ");

export function getFocusable(root: HTMLElement | null): HTMLElement[] {
  if (!root) return [];
  return Array.from(
    root.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR),
  ).filter(
    (el) => !el.hasAttribute("hidden") && el.closest("[hidden]") === null,
  );
}

export function isTopmostDialog(dialog: HTMLElement | null): boolean {
  if (!dialog) return false;
  const dialogs = document.querySelectorAll('[role="dialog"]');
  return dialogs[dialogs.length - 1] === dialog;
}

export function trapDialogTab(
  event: KeyboardEvent,
  dialog: HTMLElement | null,
): void {
  if (event.key !== "Tab" || !dialog) return;

  const focusable = getFocusable(dialog);
  if (focusable.length === 0) {
    event.preventDefault();
    dialog.focus();
    return;
  }

  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  const active = document.activeElement;

  if (event.shiftKey) {
    if (active === first || active === dialog || !dialog.contains(active)) {
      event.preventDefault();
      last.focus();
    }
  } else if (active === last || !dialog.contains(active)) {
    event.preventDefault();
    first.focus();
  }
}

/** Moves a dialog overlay to <body> so transformed, blurred, or clipped
 * ancestors cannot become its containing block, runs initial focus, and
 * restores focus to the triggering element on unmount. */
export function portal(node: HTMLElement, onMountFocus?: () => void) {
  const previousFocus =
    document.activeElement instanceof HTMLElement
      ? document.activeElement
      : null;
  document.body.appendChild(node);
  onMountFocus?.();
  return {
    destroy() {
      node.remove();
      if (previousFocus && previousFocus.isConnected) {
        previousFocus.focus();
      }
    },
  };
}
