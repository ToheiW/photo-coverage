import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { UnlistenFn } from "@tauri-apps/api/event";

export type DropEventType = "enter" | "over" | "leave" | "drop";
export type FileDropHandler = (type: DropEventType, paths: string[]) => void;

const stack: FileDropHandler[] = [];
let unlistenWebview: UnlistenFn | undefined;
let attaching = false;
let subscriptionGen = 0;

function ensureAttached() {
  if (unlistenWebview || attaching) return;
  attaching = true;
  const gen = ++subscriptionGen;

  getCurrentWebview()
    .onDragDropEvent((event) => {
      const top = stack[stack.length - 1];
      if (!top) return;
      const payload = event.payload;
      if (payload.type === "enter" || payload.type === "over") {
        top(payload.type, []);
      } else if (payload.type === "leave") {
        top("leave", []);
      } else if (payload.type === "drop") {
        top("drop", payload.paths);
      }
    })
    .then((fn) => {
      attaching = false;
      if (gen !== subscriptionGen || stack.length === 0) {
        fn();
      } else {
        unlistenWebview = fn;
      }
    })
    .catch(() => {
      attaching = false;
    });
}

function detachIfEmpty() {
  if (stack.length > 0) return;
  subscriptionGen += 1;
  attaching = false;
  if (unlistenWebview) {
    const fn = unlistenWebview;
    unlistenWebview = undefined;
    fn();
  }
}

/**
 * Listens to native file drag/drop on the window using a LIFO ownership stack.
 * Only the topmost mounted handler (e.g. PictureField > ActivityPane > global
 * Inbox drop handler) receives events, preventing duplicate imports.
 */
export function onFileDrop(handler: FileDropHandler): () => void {
  const previousTop = stack[stack.length - 1];
  if (previousTop) {
    previousTop("leave", []);
  }
  stack.push(handler);
  ensureAttached();

  let disposed = false;
  return () => {
    if (disposed) return;
    disposed = true;
    const index = stack.lastIndexOf(handler);
    if (index !== -1) {
      stack.splice(index, 1);
    }
    detachIfEmpty();
  };
}
