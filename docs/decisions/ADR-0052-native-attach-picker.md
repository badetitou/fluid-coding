# ADR-0052 — Attach a chat file through the operating system's picker

- Status: proposed
- Date: 2026-11-30
- Amends: ADR-0049 (item 2: the path is no longer pasted by the user)

## Context

ADR-0049 attaches a file by reference. The browser cannot give the absolute path of a file it has
chosen, so the first version asked the user to paste the path into a text field. Users want one
paperclip button beside the send button that opens the computer's own file picker and attaches the
chosen file to the conversation being started.

## Decision

1. **The server opens the picker.** `POST /agents/attachments/pick` runs on the local server, which
   runs on the user's machine. On macOS it shows the system file chooser (`osascript`, `choose file`)
   and answers `{ path }` with the chosen absolute path, or `{ path: null }` when the user cancels.
   A cancel is not an error. Other platforms answer 503 with a message.
2. **The attachment still goes through ADR-0049.** The web app then calls
   `POST /agents/attachments` with the path, which returns the reference and its status. Nothing is
   copied, and the run checks the file again at send time.
3. **The web app shows a paperclip, not a field.** The button sits beside Send and has the label
   "Attach a file". It is disabled while a pick runs and at the attachment limit. The chips and any
   error from the pick sit above the composer row.

## Consequences

- The server now starts a child process, the one place it shows UI. The process is `osascript` with
  a fixed script; the path it returns is validated as before (absolute, checked in Rust).
- A pick waits for the user to answer the dialog; no timeout is set, so a dialog left open keeps the
  request open until it is answered or cancelled.
- Browser mock mode returns a fixed sample path, so the chip can be seen without the server.
- Drag and drop, previews and multi-file selection are out of scope.

## Alternatives considered

- **`<input type="file">`.** Rejected: the browser returns the file's content and name, not its
  absolute path, which would copy the file and break ADR-0049.
- **A native shell bridge (IPC to the macOS app).** Rejected for now: it needs a second channel from
  the web app to the shell, while the local server already runs on the same machine.
