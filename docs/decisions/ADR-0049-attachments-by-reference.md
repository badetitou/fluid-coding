# ADR-0049 — Chat attachments are read by reference from outside the project

- Status: proposed (implemented in PR #92, to validate)
- Date: 2026-11-27
- Reset note: ADR-0041, which it amends, is archived.
- Deciders: Benoit (to validate)
- Amends: ADR-0041 (streamed agent runs), ADR-0038 (shared chat field)

## Context

Users want to hand the agent a file that lives outside the project, such as a PDF spec, a screenshot
or a screen recording, and ask about it in a chat. Until now a chat message carried only text and the
`files` list of `AgentRequest`, which names project-relative paths that the agent works on.

Reading a file outside the repository is a boundary change. The server would open a path chosen by
the user that is not under the project root, so the rule that every read stays inside the workspace
(the edit slice rejects traversal) no longer holds for these reads. The file must not be copied into
`.fluid/` or `.fluid-coding/`, because that would duplicate user data into the repository and its
caches.

## Decision

1. **An attachment is a reference, not a copy.** A chat message may carry attachments. Each one is
   `{ id, name, absolutePath, mediaType, sizeBytes, modifiedAt }`. The server records the absolute
   path and the metadata it read when the user attached the file. Nothing is written next to the file
   or into the project.
2. **Reads of external paths are explicit and validated in Rust.** The agent run routes (`run`, `start`)
   refuse a reference with a relative path or a message with more than 10 attachments (400). Each
   reference is then checked at send time: its status is `missing`, `unreadable`, `unsupported` or
   `ready`. A missing or unreadable file is not a request error; the run goes ahead and the status
   reaches the agent. No path is read implicitly: a file is looked at only when the user sends the
   message that carries it.
   At attach time, `POST /agents/attachments` takes `{ path }` (an absolute path) and returns the
   reference with its metadata and status, so the chip can show a problem before the message is sent.
   Browsers do not expose a file's absolute path, so the chat takes the path as text the user pastes.
   The run checks each reference again, because the file may have moved since.
3. **Support is decided by media type, in Rust.** Images (`image/png`, `image/jpeg`, `image/webp`,
   `image/gif`) and PDFs (`application/pdf`) are supported. Other types (for example `video/*`) are
   reported as `unsupported`. A PDF without a PDF header is reported as `unreadable`. Each attachment
   has a per-item status; the chat shows it, and the agent receives the status in its prompt so it
   says so in its reply.
   The reference travels to the agent in `AgentRequest.attachments` through `AgentPort`. The agent reads
   a ready file with its own read tool. The server does not extract or inline its content. Claude Code
   may read outside its working directory only when that folder is granted, so for a ready attachment
   the server adds `--add-dir=<folder of the file>` to the run. Other providers get no extra grant; a
   file they cannot open is for them to report in their reply.
4. **The chat shows references, not previews.** The UI renders each attachment as a filename chip with
   its status. Thumbnails and PDF first-page previews are out of scope.
5. **Failure is visible.** A reference whose file is missing or moved produces a visible error on its
   chip and in the agent prompt. It is never dropped silently.

## Consequences

- The server now looks at files outside the project root: the status check opens the file's header.
  It is limited to attachments the user explicitly sent. Each decision is logged with `tracing` (name,
  media type, status) when the run starts.
- The agent reads external files through its own tools, granted by `AgentPort` run arguments; no adapter
  gets a private file loop (AGENTS.md rule 5). Granting a folder gives the run read access to every file
  in it, not only the attached one; this is the cost of the Claude CLI's permission model.
- A file moved after it was attached shows as missing on the next send; the reference is never re-resolved
  silently. Each chat turn stores its references with the status its run saw (`ChatTurn.attachments`),
  so the chip is shown again after a reload.
- Contract changes (Rust structs, `packages/contracts`, fixtures) are required and tested on both sides.

## Alternatives considered

- **Copy the file into `.fluid-coding/attachments/`.** Rejected: it duplicates user data and its size,
  and the issue asks for references.
- **Let the agent read the path itself through its own tools.** Rejected: each CLI would need its own
  permission setup, and unsupported types would still reach the agent silently. The server validates
  first so every status is honest and typed.
- **Accept only images.** Rejected for now: PDFs are the most common external document. Video is
  listed as unsupported so the chat can say so clearly.
