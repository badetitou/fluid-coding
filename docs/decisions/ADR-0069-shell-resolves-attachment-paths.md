# ADR-0069 — The native shell resolves attachment paths

- Status: proposed
- Date: 2026-12-10
- Deciders: Benoit (to validate)
- Amends: [ADR-0049](./ADR-0049-attachments-by-reference.md), point 2 (how a path is obtained)

## Context

ADR-0049 keeps a chat attachment as a reference: the server records an absolute path and reads the file
only when the message is sent. Point 2 added that "browsers do not expose a file's absolute path, so the
chat takes the path as text the user pastes", and the composer rendered a small field for that. Typing an
absolute path by hand is not a file picker: it is slow, easy to get wrong, and it hid the feature from
anyone who did not already know it existed.

WKWebView (the macOS shell, ADR-0020/0025) has the same limitation as Safari: `<input type="file">`,
`DataTransfer.files` and `ClipboardEvent.clipboardData` all hand the page bytes, never a path. Only the
native side can name the file. That side already exists and already talks to the page over
`window.ipc` for the titlebar drag strip.

## Decision

1. **The shell, not the page, resolves the path.** The `fluid-coding` window offers three ways in, and all
   three end at the same receiver:
   - **Attach button** → `NSOpenPanel` (files only, multiple selection). The absolute paths come from
     `panel.URLs`.
   - **Drop** on the window → wry's `DragDropEvent::Drop` carries the dropped paths. A file drop is always
     taken, because WebKit would otherwise navigate the webview to the file; the paths are attached only
     while a composer is on screen.
   - **Paste** in the prompt line → the page asks the shell, which reads `NSPasteboard` for file URLs (a
     file copied in Finder). Clipboard pixels, such as a screenshot, have no path and are left to the
     page: the copy the paste becomes is not an attachment.
2. **One channel, one shape.** The page posts `{ "kind": "attach-pick" }`, `{ "kind": "attach-paste" }` or
   `{ "kind": "attach-drop", "enabled": boolean }` on `window.ipc`. The shell answers by calling
   `window.__fluidAttachPaths([absolutePath, …])`. It never answers with anything but paths, and an empty
   answer means "nothing was chosen", not an error.
3. **Nothing about the reference changes.** The paths still go to `POST /agents/attachments`, which returns
   the `AttachmentRef` with its metadata and status (ADR-0049), and the run still re-checks each reference.
   The shell neither reads the file nor decides whether it is supported.
4. **The panel is AppKit's, on the main thread.** AppKit panels and the pasteboard may only be touched on
   the main thread, so an IPC message queues the work and wakes the event loop (`EventLoopProxy`); the
   event loop drains the queue. A cancelled panel is silent.
5. **A browser keeps the pasted-path field.** `pnpm dev` and any plain browser have no shell. The attach
   button there reveals the field ADR-0049 described, because that is the only way a browser can name a
   file. No second copy path is introduced.

## Consequences

- The dock's attach button opens the macOS file panel; dropping or pasting a file in the composer works
  without the user knowing an absolute path is involved. The chip shows the file's name and status as
  before.
- The `fluid-cli` shell gains `NSOpenPanel`, `NSPasteboard`, `objc2-app-kit` features and a drop handler.
  No `fluid-core` or `fluid-index` code changes, and the web app gains no filesystem access: the boundary
  of ADR-0049 (the server reads the file) is intact.
- The dialog is modal: the window does not repaint while it is open, like any native panel.
- A file dropped anywhere in the window is attached to the composer on screen; dropped where no composer
  is mounted (History) it is taken and ignored, never navigated to. There is no per-target drop zone yet.
- Pasting a screenshot still does nothing; supporting it would mean writing the pixels to a file, which
  ADR-0049's "no copy" clause rules out today.
- Windows and Linux builds of the shell keep the browser fallback; the native bridge is `cfg(macos)`.

## Alternatives considered

- **`<input type="file">` and upload the bytes.** Rejected: it breaks ADR-0049 (no copy, no side store) and
  makes the server own transient user data. It also cannot express "this file, on disk, now".
- **`showOpenFilePicker()` (File System Access API).** Rejected: the handle exposes `name` only; the path
  is still hidden. It is also unavailable in WKWebView.
- **Ask the server to open the dialog.** Rejected: AppKit lives in the shell, and a headless server process
  has no window to attach a panel to. The shell owns the native surface (ADR-0064's View/Agent split).
- **A text field with a "Browse…" button that runs `osascript`.** Rejected: an extra process, a second
  permission surface, and no guarantee the panel belongs to the app.
