# ADR-0083: The session summary carries the last run's activity

Status: accepted (#330)

## Context

The Board card must show the model, tool-call counters and a short timeline of the agent run. The list
endpoint returns `ChatSessionSummary` for every conversation, so loading whole transcripts there is too costly.

## Decision

`ChatSessionSummary` gains `lastRunModel`, `lastRunTools` and `lastRunSteps`, all optional or defaulted. They
are derived in `fluid-core` (`run_activity.rs`, pure) from the last turn. Two optional fields are added to the
stored data: `ChatTurn.model` and `ToolActivity.at` (stamped by the server while the run streams, since core
has no clock). No new storage file.

## Consequences

- An older server's answer still parses; an older session file reads with `model` and `at` absent.
- Step times have the granularity of the progress tick, not the agent's own clock.
- Tool classification is by tool name; unknown tools count in `total` only.
