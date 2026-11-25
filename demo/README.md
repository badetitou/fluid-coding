# Demo videos

Short reels for testers, built from **real screenshots of the installed `fluid-coding.app`**. Owner:
Claude (task [local:1](../.claude/issues/1-demo-videos.md)).

| Clip | Shows | Source |
| --- | --- | --- |
| [`01-map-and-tasks.mp4`](./01-map-and-tasks.mp4) | Map-first home, current change summary, Change Brief and Tasks board | `screenshots/01-home.png` → `screenshots/02-tasks.png` |
| [`02-agent-patch-checkpoint.mp4`](./02-agent-patch-checkpoint.mp4) | Agent dock, proposed patch hunks, checkpoint restore | `screenshots/04-agents.png` |
| [`03-editor-providers-narrative.mp4`](./03-editor-providers-narrative.mp4) | Monaco editor, file tabs, provider panel, "Open in VS Code" | `screenshots/03-code.png` |

Each reel is 7 seconds, 1280×720 H.264, silent. They are animated slides built with
[`scripts/make-demo-videos.sh`](../scripts/make-demo-videos.sh): zoom/pan and a crossfade over the real
UI captures. They are **not** literal screen recordings, and no AI-generated UI is shown. Regenerate
them with:

```bash
bash scripts/make-demo-videos.sh
```

This folder is documentation, not a runtime asset: the app does not read it. These reels are parked —
they are **not** shown on the showcase site. The site copies only the screenshots below.
