# ADR-0086 — The Run timeline is drawn by coding-agent-timeline, fed by mapped telemetry

- Status: proposed
- Date: 2026-12-15
- Amends: ADR-0085 (the Run timeline "reads one model": it now reads it through a mapping)
- Contract: [docs/contracts/cat-timeline.md](../contracts/cat-timeline.md)
- Issue: #413 (slices #414 to #417)

## Context

The Run timeline (`apps/web/src/pages/aiReview/runTimeline/`, about 700 lines) draws the agents of the
selected sessions as bars on a shared time axis. Telemetry now carries real timing (#398, #407, #412), so
the page no longer has to be a thin native view.

[coding-agent-timeline](https://github.com/Evref-BL/coding-agent-timeline) (CAT, npm
`@evref-bl/coding-agent-timeline`, Apache-2.0) is a timeline of AI coding sessions: prompts, tool calls by
kind with duration and failure, subagents, compactions, tokens and cost. Its `/viewer` entry mounts the
same viewer in another application (`createTimeline`, `mountTimeline`) from a JSON dataset (`docs/data.md`,
version 2). The CLI builds that dataset by reading Claude Code and Codex transcripts on disk. Neither the
viewer entry nor the data entry reads files or runs a server.

## Decision

1. **Draw the Run timeline with CAT's viewer.** The `run-timeline` AI view lazy-loads
   `@evref-bl/coding-agent-timeline/viewer`, makes the timeline in an effect and destroys it in the cleanup.
   New snapshots go in through `replaceData`. The native page, plot, bar, toolbar and `model.ts` are
   deleted in the same PR that adds the viewer (#417): there is never a second timeline to maintain.

2. **The dataset comes from fluid's own telemetry, mapped in Rust.** A pure function in `fluid-core`
   turns a `SessionTrace` (spans, not transcripts on disk) into CAT data v2 and is tested against a fixture
   (#415). An API route serves it (#416). The web passes it to the viewer untouched: no client-side
   recomputation (CLAUDE.md rule 1). We do not run the CAT CLI, so the app gains no Node runtime
   dependency and the timeline shows what fluid recorded, for every provider with an adapter, not only
   Claude Code and Codex.

3. **Only the viewer entry is a dependency.** `@evref-bl/coding-agent-timeline` is pinned to an exact
   version (0.9.0 at writing; it is pre-1.0, so no range). We import `/viewer` only, in a lazy chunk. The
   `/data` entry (Zod) is imported by tests only, to validate the fixture against CAT's own reader. The
   chunk is excluded from the initial-JS budget like cytoscape (ADR-0081), and its size is measured and
   recorded in `docs/quality/performance.md` by #417. If it is not lazy-loadable within reason, this ADR is
   revisited before the native page is deleted.

4. **The data contract is CAT's, and we pin it.** We emit `v: 2` and nothing else. A CAT release that needs
   data v3 is an amendment to this ADR with a new mapping, never a silent bump. The Rust fixture is checked
   against a vendored copy of CAT's `data.schema.json` (with its source version) and, in the web tests,
   through `readData`.

5. **What we do not map is empty, not invented.** CAT's git, pull request, release and repository lanes
   (`repos`, `commits`, `prs`, `releases`) are empty arrays: fluid has the Model and the forge port for
   those and they are out of scope here. `plugins` is `{}`. A run whose spans have no recorded timing (a
   transcript rebuilt without start and end times, ADR-0046 and ADR-0085 point 3; "no recorded timing" is defined in the contract) is not mapped: the route answers a typed
   `no_timing` error and the page keeps today's "No timing recorded for this run" state. Never a made-up
   duration.

6. **Isolation.** CAT mounts each surface in an open shadow root with constructed stylesheets, so it does
   not collide with the Tailwind/shadcn styles (ADR-0082) and we do not restyle it. We pass the app's
   light or dark theme to it. Export, report and reading-from-disk are CAT features we do not surface.

## Consequences

- One timeline, drawn by a maintained viewer, fed by the model the telemetry ADRs already fixed.
- A new dependency, 0.x, with a data contract we do not own. The pin, the vendored schema and the
  validation in tests are the guard; a viewer upgrade is a PR with its own fixture run.
- The mapping loses sub-second precision: CAT times are whole seconds and durations tenths of a second.
  Order inside one second is kept by the order of `calls`. The contract doc says so.
- CAT's prompt text and answers are empty unless the `messages` capture level is on (ADR-0085 point 4);
  the viewer then shows calls and timing without prompt text. Resolving captured content into the
  dataset is a later, separate decision because it reads the local trace file.
- Contract change under CLAUDE.md rule 2: #416 adds the Rust struct (or an opaque pass-through typed by
  the CAT schema), `pnpm contracts:gen`, the zod schema and the shared fixture, with tests on both sides.

## Alternatives rejected

- **Run the CAT CLI from the server.** Least code, but it adds Node 22.15 to the runtime of a Rust app and
  the macOS shell, ignores the telemetry we just fixed, and only knows the transcripts of two hosts.
- **Keep the native page and borrow CAT's ideas.** Two timelines to maintain, and the native one has no
  subagent lanes, failure classes or token view.
- **An iframe of CAT's standalone page.** It needs a built page per dataset and shares no state with the
  app; the embed API exists for this.
