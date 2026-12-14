# Chat sessions

Durable IDE chat history is stored per project in `.fluid-coding/sessions/<id>.json`.
The Rust `ChatSession` struct owns the wire shape; `chatSessionSchema` validates HTTP responses.
The shared example is [`fixtures/contracts/chat-sessions.json`](../../fixtures/contracts/chat-sessions.json).

## Invariants

- Session ids contain only ASCII letters, numbers, `-`, and `_`, and are at most 80 characters.
- One file contains one conversation; each successful agent run appends one immutable turn.
- Writes use a temporary sibling file followed by an atomic rename.
- A turn records the user prompt, agent session id, factual messages, patch proposals, and creation
  time.
- Project activation switches the store root. Histories never leak across configured projects.
- Rename changes only the display title. Delete removes exactly one validated session file.

## Summary: the last run of a conversation (#330)

`GET` of the session list returns `ChatSessionSummary` rows. Besides `runState`, `lastMessageTail` and
`lastRunStartedAt`, a row describes the conversation's last turn for the Board card. All fields are derived
from the stored turn when the list is built (`run_activity.rs`); the list never loads more than it did.
Older answers omit them and parse to the defaults.

| Field | Shape | Meaning |
| --- | --- | --- |
| `lastRunModel` | string, optional | Model the run asked for (the chat's choice, else the provider's saved one). Absent when the provider ran on its default. |
| `lastRunTools` | `{ total, searches, edits }` | Counts of the conversation's own tool calls. `searches`: read, grep, glob, fetch. `edits`: edit, write, patch, delete. Shell commands and other calls count only in `total`. Sub-agent calls are not counted. |
| `lastRunSteps` | `[{ label, at, kind }]`, up to 5, newest last | `label` is the tool name plus its first summary line (a path keeps its last two segments), `at` is RFC 3339, `kind` is `search`, `edit` or `other`. |

Storage: `ChatTurn.model` and `ToolActivity.at` are new optional fields in the session file. The server stamps
`at` as each batch of run events arrives, so it is the time the server first saw the call (about one second
of granularity). A call stored before this has no `at`; its step shows the turn start.
