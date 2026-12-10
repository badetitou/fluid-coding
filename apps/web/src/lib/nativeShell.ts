/**
 * The macOS shell hosts the page in WKWebView and exposes `window.ipc` (see
 * `crates/fluid-cli/src/native.rs`). WKWebView never gives page scripts an absolute path, so the
 * shell resolves a picked, dropped or pasted file itself and calls the page back with the paths
 * (ADR-0069). A plain browser has no bridge: the attach control then falls back to a pasted path.
 */

/** The global the shell calls with absolute paths; it is the only channel back into the page. */
const ATTACH_PATHS_RECEIVER = '__fluidAttachPaths';

export type ShellCommand =
  | { kind: 'attach-pick' }
  | { kind: 'attach-paste' }
  | { kind: 'attach-drop'; enabled: boolean };

interface ShellBridge {
  postMessage(message: string): void;
}

interface ShellPage {
  ipc?: ShellBridge;
  __fluidAttachPaths?: (paths: unknown) => void;
}

type PathHandler = (paths: readonly string[]) => void;

const handlers = new Set<PathHandler>();
let receiverInstalled = false;

function page(): ShellPage | null {
  return typeof window === 'undefined' ? null : (window as unknown as ShellPage);
}

function bridge(): ShellBridge | null {
  const ipc = page()?.ipc;
  return ipc && typeof ipc.postMessage === 'function' ? ipc : null;
}

/** True only inside the macOS window; never in a browser tab and never during a server render. */
export function isNativeShell(): boolean {
  return bridge() !== null;
}

/** Sends one command to the shell; false means there is no shell to talk to. */
export function postShellCommand(command: ShellCommand): boolean {
  const shell = bridge();
  if (!shell) return false;
  shell.postMessage(JSON.stringify(command));
  return true;
}

/** Arms the shell's file drop while a composer is on screen, so a drop elsewhere keeps the page's
 *  own behaviour. */
export function setAttachmentDrops(enabled: boolean): void {
  postShellCommand({ kind: 'attach-drop', enabled });
}

/** Asks the shell to show its file panel; the paths arrive through {@link subscribeAttachmentPaths}. */
export function pickAttachments(): void {
  postShellCommand({ kind: 'attach-pick' });
}

/** Asks the shell for the file on the pasteboard; pixels without a file are left to the page. */
export function pasteAttachments(): void {
  postShellCommand({ kind: 'attach-paste' });
}

/** Paths the shell resolved from a pick, a drop or a paste. Returns the unsubscribe. */
export function subscribeAttachmentPaths(handler: PathHandler): () => void {
  const target = page();
  if (target && !receiverInstalled) {
    target.__fluidAttachPaths = (paths: unknown) => {
      for (const listener of [...handlers]) listener(incomingShellPaths(paths));
    };
    receiverInstalled = true;
  }
  handlers.add(handler);
  return () => {
    handlers.delete(handler);
  };
}

/** The shell is trusted, but its payload is still shape-checked: only non-empty path strings pass. */
export function incomingShellPaths(value: unknown): string[] {
  if (!Array.isArray(value)) return [];
  return value.filter((item): item is string => typeof item === 'string' && item.trim().length > 0);
}
