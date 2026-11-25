---
id: 1
title: Record demo videos in demo/
status: todo
created: 2026-11-25
updated: 2026-11-25
labels: demo,docs
assignees: claude
milestone: M0
---

## Context

The first prerelease is a full editing loop, not a read-only viewer. Testers need short, concrete
clips that show the installed macOS app doing real work. I own this task; recordings live in `demo/`.

## Acceptance criteria

- [ ] Create `demo/` with compressed screen recordings of the installed `fluid-coding.app`.
- [ ] Cover the map-first home and the Tasks board with a Change Brief handoff.
- [ ] Cover chat-driven propose → review patch → apply → checkpoint restore with explicit trust.
- [ ] Cover Monaco editing, provider queries, narrative-as-enrichment and “Open in VS Code”.
- [ ] Add a short `demo/README.md` index naming each clip and the command/flow it demonstrates.

## Out of scope

- Editing the release workflow or changing the app to make a clip look better.
- Publishing clips outside this repository.
