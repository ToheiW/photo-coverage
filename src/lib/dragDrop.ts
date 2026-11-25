import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { UnlistenFn } from "@tauri-apps/api/event";

export type DropEventType = "enter" | "over" | "leave" | "drop";

/**
 * Listens to native file drag/drop on the window. Returns an unlisten function.
 * Only one component at a time should treat drops as its own.
 */
export function onFileDrop(
  handler: (type: DropEventType, paths: string[]) => void,
): () => void {
  let unlisten: UnlistenFn | undefined;
  let disposed = false;

  getCurrentWebview()
    .onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === "enter" || payload.type === "over") {
        handler(payload.type, []);
      } else if (payload.type === "leave") {
        handler("leave", []);
      } else if (payload.type === "drop") {
        handler("drop", payload.paths);
      }
    })
    .then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });

  return () => {
    disposed = true;
    unlisten?.();
  };
}
