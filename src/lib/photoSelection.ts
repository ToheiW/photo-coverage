export interface SelectionState<K> {
  selected: Set<K>;
  anchor: K | null;
}

/**
 * Computes the next selection and anchor after a tile click (supports plain
 * click, Cmd/Ctrl toggle, and Shift range selection).
 */
export function applySelectionClick<K>(
  orderedKeys: readonly K[],
  current: SelectionState<K>,
  key: K,
  modifiers: { shiftKey: boolean; metaKey: boolean; ctrlKey: boolean },
): SelectionState<K> {
  if (modifiers.shiftKey && current.anchor !== null) {
    const anchorIdx = orderedKeys.indexOf(current.anchor);
    const targetIdx = orderedKeys.indexOf(key);
    if (anchorIdx >= 0 && targetIdx >= 0) {
      const start = Math.min(anchorIdx, targetIdx);
      const end = Math.max(anchorIdx, targetIdx);
      const next =
        modifiers.metaKey || modifiers.ctrlKey
          ? new Set(current.selected)
          : new Set<K>();
      for (let i = start; i <= end; i += 1) {
        next.add(orderedKeys[i]);
      }
      return { selected: next, anchor: current.anchor };
    }
  }

  if (modifiers.metaKey || modifiers.ctrlKey) {
    const next = new Set(current.selected);
    let anchor = current.anchor;
    if (next.has(key)) {
      next.delete(key);
      if (anchor === key) {
        anchor = orderedKeys.find((entry) => next.has(entry)) ?? null;
      }
    } else {
      next.add(key);
      anchor = key;
    }
    return { selected: next, anchor };
  }

  return { selected: new Set([key]), anchor: key };
}

export function toggleSelectionKey<K>(
  current: Set<K>,
  key: K,
): SelectionState<K> {
  const next = new Set(current);
  if (next.has(key)) {
    next.delete(key);
  } else {
    next.add(key);
  }
  return { selected: next, anchor: key };
}

/**
 * Drops keys that no longer exist in `validKeys`, returning `null` if nothing
 * changed so callers avoid redundant reactive assignments.
 */
export function pruneSelection<K>(
  current: SelectionState<K>,
  validKeys: ReadonlySet<K>,
): SelectionState<K> | null {
  let changed = false;
  const next = new Set<K>();
  for (const key of current.selected) {
    if (validKeys.has(key)) {
      next.add(key);
    } else {
      changed = true;
    }
  }
  const nextAnchor =
    current.anchor !== null && !validKeys.has(current.anchor)
      ? null
      : current.anchor;
  if (!changed && nextAnchor === current.anchor) {
    return null;
  }
  return { selected: next, anchor: nextAnchor };
}
