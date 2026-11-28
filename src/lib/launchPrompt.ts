let hasBooted = false;
let pendingActivityId: number | null = null;

/** Queues the last-opened activity ID for the launch toast on the first boot of the session. */
export function beginLaunch(lastActivityId: number | null): void {
  if (hasBooted) return;
  hasBooted = true;
  pendingActivityId = lastActivityId;
}

/** Returns and clears any pending launch-toast activity ID. */
export function consumeLaunchActivityId(): number | null {
  const id = pendingActivityId;
  pendingActivityId = null;
  return id;
}

/** Resets launch state for test isolation. */
export function resetLaunchPrompt(): void {
  hasBooted = false;
  pendingActivityId = null;
}
