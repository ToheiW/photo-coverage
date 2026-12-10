export interface SelectionState<K> {
  selected: Set<K>;
  anchor: K | null;
}

/**
 * Selects a contiguous range from `current.anchor` to `key` along
 * `orderedKeys`. Falls back to selecting `key` alone if no valid anchor exists.
 */
export function selectRange<K>(
  orderedKeys: readonly K[],
  current: SelectionState<K>,
  key: K,
  additive = false,
): SelectionState<K> {
  if (current.anchor !== null) {
    const anchorIdx = orderedKeys.indexOf(current.anchor);
    const targetIdx = orderedKeys.indexOf(key);
    if (anchorIdx >= 0 && targetIdx >= 0) {
      const start = Math.min(anchorIdx, targetIdx);
      const end = Math.max(anchorIdx, targetIdx);
      const next = additive ? new Set(current.selected) : new Set<K>();
      for (let i = start; i <= end; i += 1) {
        next.add(orderedKeys[i]);
      }
      return { selected: next, anchor: current.anchor };
    }
  }

  const next = additive ? new Set(current.selected) : new Set<K>();
  next.add(key);
  return { selected: next, anchor: key };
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
    return selectRange(
      orderedKeys,
      current,
      key,
      modifiers.metaKey || modifiers.ctrlKey,
    );
  }

  if (modifiers.metaKey || modifiers.ctrlKey) {
    return toggleSelectionKey(current.selected, key, orderedKeys, current.anchor);
  }

  return { selected: new Set([key]), anchor: key };
}

/**
 * Toggles a single key in `current` without discarding other selected keys.
 */
export function toggleSelectionKey<K>(
  current: Set<K>,
  key: K,
  orderedKeys?: readonly K[],
  currentAnchor?: K | null,
): SelectionState<K> {
  const next = new Set(current);
  let anchor: K | null = currentAnchor ?? key;
  if (next.has(key)) {
    next.delete(key);
    if (anchor === key) {
      anchor = orderedKeys
        ? (orderedKeys.find((entry) => next.has(entry)) ?? null)
        : (next.values().next().value ?? null);
    }
  } else {
    next.add(key);
    anchor = key;
  }
  return { selected: next, anchor };
}

/**
 * Toggles an entire group of keys: selects all of them unless every key in the
 * group is already selected, in which case removes all of them.
 */
export function toggleSelectionGroup<K>(
  current: Set<K>,
  groupKeys: readonly K[],
): SelectionState<K> {
  const next = new Set(current);
  const allSelected =
    groupKeys.length > 0 && groupKeys.every((key) => next.has(key));
  if (allSelected) {
    for (const key of groupKeys) {
      next.delete(key);
    }
    return { selected: next, anchor: next.values().next().value ?? null };
  }
  for (const key of groupKeys) {
    next.add(key);
  }
  return { selected: next, anchor: groupKeys[0] ?? null };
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
