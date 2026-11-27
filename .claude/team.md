# Team — fluid-coding

Last retro: 2026-11-26

## Agents

| Agent | Model | Does | Doesn't |
| --- | --- | --- | --- |
| scout | haiku | read-only exploration, answers with references (project copy) | edit |
| implementer | sonnet | one brief → one minimal branch, runs the Rust and web gates (project copy) | widen scope |
| reviewer | sonnet | quick single-pass review of a small diff against AGENTS.md (project copy) | edit |
| designer | sonnet | one UI or motion piece from a brief, every state, uses existing tokens (project copy) | add a dependency silently |
| adversarial-reviewer | sonnet | tries to break UI changes, reports only reproduced findings (plugin agent, as-is) | edit |

Review team (`review-team` skill, before merge of parallel task branches): `review-correctness`,
`review-stability`, `review-style` (haiku), `review-tests`, `review-contract`, `review-verifier` — plugin agents, as-is.

Research team: not used (no literature work). Specialist `pharo-dev`: not used (no Pharo code in this repo).

Rules for implementer runs:
- Every finished implementer run ends with a pushed branch and a draft PR (implementer step 6). A run that
  ends without a PR URL is not done; check `gh pr list --head <branch>` before accepting its report.

Rules for spawning agents (from the 2026-11-26 retro):
- Pass `model` on every `Agent` call: sonnet for code and UI, haiku for read-only or mechanical work, opus only
  for a one-off final review. Without it a `general-purpose` agent inherits the session model (Opus): 14 of 36
  subagents in the first retro period ran on Opus this way.
- UI and browser verification go to `designer` or `adversarial-reviewer`, not the main loop.

## Skills

- badetitou-team: `task-prep`, `github-flow`, `team-retro`, `review-team`
- stack: none installed yet; `vscode-extension` does not apply
- other: none

## MCP servers

| Server | Where | Used for |
| --- | --- | --- |
| (none project-local) | — | the global `pharo` server in `~/.claude.json` is for Pharo work, not this repo |

## GitHub

- Repo: badetitou/fluid-coding
- Project: badetitou user project #7 "fluid-coding" (node id `PVT_kwHOAF78j84BtWjC`), linked to the repo, holds issues #1–#8.
  Status field `PVTSSF_lAHOAF78j84BtWjCzhrgbnk`; options: Todo `f75ad846`, In Progress `47fc9ee4`, In Review `6b5a7add`, Done `98236657`.
- Open issues (at setup): #1 showcase, #2 plugin tiers, #3 multi-repo workspaces, #4 frontend project awareness,
  #5 first-run setup, #6 native window, #7 real project files, #8 forge PR/MR review.

## Local

- `.claude/issues/1-demo-videos.md` is a parked local task from before the GitHub remote; leave it alone.

## Notes from retros

- 2026-11-26: team set up from AGENTS.md and STATUS.md. Product focus: code review with static and AI tools,
  user feedback loop, design and fluid animation.
- 2026-11-26 retro: the unexplained Opus subagent tokens came from `general-purpose` agents spawned without a
  `model` argument (their `meta.json` shows `"model":"opus"`). Fixed by the rule above.
