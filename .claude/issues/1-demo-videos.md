---
id: 1
title: Record demo videos in demo/
status: in-progress
parent: null
branch: 1-record-demo-videos-in-demo
remote: null
created: 2026-11-25T00:00:00Z
updated: 2026-11-27T09:48:58Z
labels: demo, docs
assignees: claude
milestone: M0
remote_key: null
symbols: null
cells: null
changes: null
pull_requests: null
---
## Context

The first prerelease is a full editing loop, not a read-only viewer. Testers need short, concrete
clips that show the installed macOS app doing real work. I own this task; recordings live in `demo/`.

## Acceptance criteria

- [x] Create `demo/` with compressed screen recordings of the installed `fluid-coding.app`.
- [x] Cover the map-first home and the Tasks board with a Change Brief handoff.
- [x] Cover chat-driven propose → review patch → apply → checkpoint restore with explicit trust.
- [x] Cover Monaco editing, provider queries, narrative-as-enrichment and “Open in VS Code”.
- [x] Add a short `demo/README.md` index naming each clip and the command/flow it demonstrates.

## Result

Three 7-second H.264 reels are in `demo/`, built from real app screenshots by
`scripts/make-demo-videos.sh`. They are animated screenshot reels, not literal screen recordings.
The user asked to park them: they are kept in the repo for later rework but are **not** published on
the showcase site, which uses static screenshots instead.

## Out of scope

- Editing the release workflow or changing the app to make a clip look better.
- Publishing clips outside this repository.