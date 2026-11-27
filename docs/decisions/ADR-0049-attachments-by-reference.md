# ADR-0049 — Chat attachments are read by reference from outside the project

- Status: proposed
- Date: 2026-11-27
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
2. **Reads of external paths are explicit and validated in Rust.** A route validates that the path is
   absolute, is a regular file, and exists at attach time. It returns a typed error for a missing,
   moved, unreadable or non-file path. No path is read implicitly: an attachment is read only when the
   user sends the message that carries it. The read is limited to the attachment list of that message.
3. **Support is decided by media type, in Rust.** Images (`image/png`, `image/jpeg`, `image/webp`,
   `image/gif`) and PDFs (`application/pdf`) are supported: their content is handed to the agent
   through `AgentPort`. Other types (for example `video/*`) are reported as `unsupported`. A PDF that
   cannot be read is reported as `unreadable`. Each attachment has a per-item status; the chat shows
   it, and the agent receives the status so it says so in its reply.
4. **The chat shows references, not previews.** The UI renders each attachment as a filename chip with
   its status. Thumbnails and PDF first-page previews are out of scope.
5. **Failure is visible.** A reference whose file is missing or moved produces a visible error on its
   chip and in the agent prompt. It is never dropped silently.

## Consequences

- The server now reads files outside the project root. This is the first such read. It is limited to
  attachments the user explicitly sent, and each read is traced like other agent inputs.
- The agent receives external content through `AgentPort`; no adapter gets a private file loop
  (AGENTS.md rule 5).
- Attachments are stored with the chat session, so the reference survives a reload. A file moved after
  attachment shows as missing on the next send; the reference is not re-resolved silently.
- Contract changes (Rust structs, `packages/contracts`, fixtures) are required and tested on both sides.

## Alternatives considered

- **Copy the file into `.fluid-coding/attachments/`.** Rejected: it duplicates user data and its size,
  and the issue asks for references.
- **Let the agent read the path itself through its own tools.** Rejected: each CLI would need its own
  permission setup, and unsupported types would still reach the agent silently. The server validates
  first so every status is honest and typed.
- **Accept only images.** Rejected for now: PDFs are the most common external document. Video is
  listed as unsupported so the chat can say so clearly.
