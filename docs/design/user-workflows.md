# User workflows and first-pages audit

Status: input for the designer (A/B mockups). Nothing here is implemented. Source: decisions up to ADR-0053,
`STATUS.md`, `docs/workflow.md`, `docs/design/*` and a read of `apps/web/src` on 2026-11-30 (branch
`claude/fluid-ux-accessibility`). The owner's complaint: fluid is good but hard to approach.

Citations are `path:line` relative to `apps/web/src/` unless they start with `docs/`. "Not verified" marks
anything read in code or docs but not run.

## 0. The product in one paragraph

A project is a local multi-repo workspace (ADR-0014). The user describes a goal in chat; the Fluid Agent
proposes an issue (ADR-0035, 0045, 0051); the issue lands on a board (local or forge, ADR-0023); "Start work"
runs an agent in an isolated git worktree (ADR-0029, 0040); the finished task is In Review; the user inspects
the worktree through the same pages (Structure, Changes, session analysis; ADR-0043, 0028) and merges or
opens a PR (ADR-0016). Target loop: `docs/workflow.md`. Shell: topbar, rail, page, agent dock, status bar
(`layout/Shell.tsx:30-52`).

## 1. The four workflows

Legend for friction tags: HIDDEN (entry point is hard to find), DUP (several entry points), JARGON, WRONG
PLACE, CHOICES (too many choices at once), DEAD (control or flow that leads nowhere).

### W1. I open a project (first run and every day)

```mermaid
flowchart TD
    L([Launch app]) --> G{FirstRunGate}
    G -->|no project, launch dir known| S[/setup: one field/]
    G -->|projects exist, none chosen| W[/welcome: recent projects/]
    G -->|project active| H[/ Home = Now /]
    S -->|Create project| R[full reload] --> H
    W -->|Open| H
    W -->|Create a new project| S
    H -->|topbar switcher| P[Switch project] --> H
```

| # | Step | Intent | Where today | What the user sees | Decision | ADR | Friction |
|---|---|---|---|---|---|---|---|
| 1.1 | App decides the first screen | "Just open my work" | `app/FirstRunGate.tsx:32-41`; `app/firstRun.ts` | "Opening fluid-coding…" then a redirect to `/welcome`, `/setup` or `/` | none | 0015, 0014 | Three possible landings with no shared frame. |
| 1.2a | Welcome (macOS, no explicit workspace) | Pick a recent project | `/welcome`, `pages/WelcomePage.tsx:29-70` | "Welcome back", primary "Create a new project", "Recent projects" + count, one "Open" row per project | Open one or create | 0014 | JARGON/DEAD: title "Welcome back" is shown even with zero projects (`:33`, `:45` says "No recent project yet"). Primary button is "create" even when recent projects exist. No Settings, no dock here (good). |
| 1.2b | First-run setup | Connect this folder | `/setup`, `pages/SetupPage.tsx:104-168` | Header "Create a project"; field "Project folder or GitHub URL" pre-filled with the launch dir (`:86-92`); "Found" card; collapsed "Details"; "Create project" | Confirm the folder; optionally open Details | 0015, `docs/design/project-create-one-field.md` | WRONG PLACE: `/setup` renders inside the full Shell (`App.tsx:46-60`): rail with 8 items, dock open with a second chat, status bar, all useless before a project exists. JARGON: button note and success text say "opens the map" (`components/setup/ApplyBar.tsx:22`, `SetupPage.tsx:157`) but the landing page is Home/Now (`:97`); "map" no longer names a page (Structure). Helper text mentions "a remote Pharo URL" (`FolderField.tsx:92`) to every user. |
| 1.3 | Setup details (optional) | Fix name, plugins, permissions | `components/setup/SetupDetails.tsx:10-16`, `DetailsReview.tsx`, `ChatForm.tsx:12`, `PermissionConsent.tsx:12` | Collapsed by default; inside: name, "Plugins and reasons", "Refine by chat", "Extra permissions" | Usually none | 0015 | Hidden until needed: right. "Refine by chat" is a second chat surface (3rd after Home bar and dock). |
| 1.4 | Land on Home | "What is going on?" | `/`, `pages/NowPage.tsx:129-153` | Title ("Pick the next task" or the current task), 2 header links, task bar, 6 numbered cards | Pick something to do | 0035, `docs/design/home-now.md` | See audit 2.1: eight blocks, three "not available yet" lines, no single call to action. |
| 1.5 | Daily: reopen | "Continue where I stopped" | Same landing; project name in topbar `layout/ProjectSwitcher.tsx:37-47` | Home with last data | Resume the current task or start next | 0014 | Nothing says "continue": Current agent and Current task are cards 1 and 2 but are empty-state text when nothing runs (`CurrentAgentCard.tsx:43-54`, `CurrentTaskCard.tsx:43-46`). |
| 1.6 | Switch project | "Work on another project" | Topbar `<details>` `ProjectSwitcher.tsx:38-76` | Owner/name chevron; menu "Projects", rows with path, "Current"; "Create a new project" | Pick one | 0014 | The switcher doubles as the only "add project" entry on desktop; Welcome is the other (DUP). Switching reloads the whole workspace (`:30`). |
| 1.7 | Reconfigure | "Add a repo / change plugins" | Status bar panel link `layout/StatusBarView.tsx:77-79`; Settings > Project | Link "Reconfigure this project" inside a facts popover | Rare | 0015, `docs/setup.md` | HIDDEN: lives under a "service ok" dot labelled "Show the facts reported by fluid-server" (`:41`). `docs/setup.md` calls it a "quiet shell footer link". |

### W2. I ask a question / describe a goal (chat, proposed issue, board)

```mermaid
flowchart TD
    A([I have a goal]) --> B{Where do I type?}
    B -->|Home task bar| C[Intake run, streamed]
    B -->|Board: New issue > Explain with the agent| C
    B -->|Dock composer| D[Coding run: Ask / Edit / Review]
    C -->|agent asks| Q[Question card] --> C
    C --> E[Draft card or set: Create task / Discard]
    E -->|Create| F[(Board: Todo, local or forge)]
    D --> G[Answer in dock, may propose patches]
```

| # | Step | Intent | Where today | What the user sees | Decision | ADR | Friction |
|---|---|---|---|---|---|---|---|
| 2.1 | Find the place to type | "Tell it what I want" | Home task bar `components/now/TaskComposer.tsx:59-98`; dock composer `components/agent/AgentRunForm.tsx:41-52`; Board form `components/TaskCreateForm.tsx:23-107` | Home: "Describe a task for this project…". Dock: "Ask about the codebase, fix an issue, or review your changes…". Board: "New issue" panel with "Outcome", "Target", "Body" and a button "Explain with the agent" | Choose which of three inputs to use | 0035, 0038 | DUP + WRONG PLACE: three chat entries; Home and dock are visually the same field (`ChatField`, ADR-0038) but do different things (intake proposes an issue, dock runs an agent). Both are visible at once on Home at >900 px because the dock starts open (`layout/Shell.tsx:15`, `layout/dockSheet.ts:15-17`). |
| 2.2 | Chat controls | "Just send it" | `components/agent/AgentControls.tsx:59-122`; `ChatField.tsx:45-81` | Per field: textarea, mode select (propose/edit/auto), provider select, model select, context chip with a file count, gear popover, send. Dock adds an attach path input and "Attach" button (`AttachControl.tsx:33-45`) | None needed, but 6 to 9 controls are shown | 0038, 0007 | CHOICES + JARGON: on Home the mode select and context chip are disabled with a title as the only explanation (`AgentControls.tsx:65-67`, `:101-102`); "propose/edit/auto" is unexplained; the context chip shows a bare number. |
| 2.3 | Send; agent works | "Wait for a proposal" | Home: `pages/now/useTaskComposer`, `NowPage.tsx:38-51`, `components/now/NowChat.tsx:31-65` | The cards fade out, the page becomes a chat titled "New task chat", bubbles "You" / "Fluid Agent · <provider>", live activity | Wait or stop | 0045 | The whole Home layout changes on first send and a "← Back to Now" button appears (`NowHeader.tsx:17-21`). Context swap is large for a one-line question. |
| 2.4 | Agent asks questions | "Answer briefly" | `components/agent/IntakeQuestionCard.tsx`; `NowChat.tsx:50-55`; `TaskComposer.tsx:78-81` | Graphical question card; the composer status says "Answer the questions below" (`TaskComposer.tsx:88`) | Answer | 0051 | Same questions render in two places (bar and chat), depending on the mode. |
| 2.5 | Review the proposal | "Is this the issue I meant?" | `components/now/ProposalCard.tsx`, `TaskDraftCard.tsx:22-50`, `TaskSetCard` | Title, body lines, sub-tasks, "Target: connected forge, else local board", "Discard", "Create task" (set: "Create issues") | Create or discard | 0035, 0023, #99 | JARGON: the user does not choose "Target"; it is a sentence that only says where it will go. Button says "Create task" while the board says "issue" (2.7). |
| 2.6 | Created | "See it on the board" | Notice with link, `TaskComposer.tsx:60-64` | "Created local:14 in the local board." + "Open the board" | Follow the link | 0023 | Key "local:14" vs card "#14" on the board (`TaskCard.tsx:68`); the source mark is a glyph with a `title` only. |
| 2.7 | Board path (manual) | "I know exactly what I want" | `/tasks` header button "New issue" `pages/TasksPage.tsx:70-72` | Form (above) and its own agent chat "Explain with the agent" | Fill or delegate | 0035 | DUP: second implementation of intake, a smaller chat (`TaskIntakeChat.tsx`) that fills the form; a set is refused and sends the user to Home (`docs/design/home-task-composer.md`, "The Board takes one issue"). |
| 2.8 | Ask a plain question (no issue) | "How does X work?" | Dock composer; welcome copy "What are we building?" (`components/agent/ChatWelcome.tsx:7`) | Answer streams in the Chat tab | None | 0041, 0024 | HIDDEN/WRONG PLACE: nothing on Home says that questions belong in the dock; Home's bar only proposes issues (`TaskComposer.tsx:96`). A user who types a question into Home gets an issue proposal. |
| 2.9 | Attach context | "Look at this file" | `AttachControl.tsx:34-45` | Input "Attach: paste an absolute file path" | Paste a path | 0049-attachments | CHOICES: always shown under the prompt; browsers hide paths, so the user must know one. |

### W3. It gets worked (start work, autowork, agent questions, streaming, failure)

```mermaid
flowchart TD
    T[(Todo)] -->|Start work| P[Worktree + agent run]
    T -->|Set autowork| Q[Autowork queue: next when no agent runs]
    Q --> P
    P -->|dock opens, streams| S[Tool calls, text]
    S -->|agent asks| A[Question card in dock] --> S
    S -->|answer settles| R[(In Review)]
    S -->|failure| F[Error in dock, task stays In Progress]
    R -->|comment| P
```

| # | Step | Intent | Where today | What the user sees | Decision | ADR | Friction |
|---|---|---|---|---|---|---|---|
| 3.1 | Choose what to start | "Do this one next" | Home "Next task" `components/now/NextTaskCard.tsx:48-81`; Board card arrow `components/TaskCardButtons.tsx:67-77`; Board detail "Start work" `components/TaskDetailActions.tsx:45-52`; drag to In Progress `components/TaskBoard.tsx:42-64` | Home: key, title, labels, excerpt, "N more todo", "Start work", "Open in board". Board: no "Start work" on the card, only an icon arrow labelled "Move from Todo and run its action" | Which task, via which entry | 0029, #98 | DUP (4 entry points) and HIDDEN: the explicit "Start work" button exists only in the detail panel (needs a card selected) and on Home; the card shows an icon-only arrow whose verb is in an aria-label. The Home card picks the next task for the user: first todo by milestone then number (`docs/design/home-now.md`, `nextTask`); no priority. |
| 3.2 | Autowork | "Let it run the queue" | `TaskDetailActions.tsx:36-44` | Button "Set autowork" / "Autowork on"; todo cards get a tiny "auto" tag (`TaskCard.tsx:69`) | Toggle per task | `docs/workflow.md` (autowork is global, one slot) | HIDDEN + JARGON: only in the detail panel; the global one-agent-slot rule is in a tooltip (`:41`). No place shows the queue or that autowork is picking the next task. Not determined: whether Home shows autowork activity. |
| 3.3 | Run starts | "Watch it begin" | `hooks/useTasksBoard.ts:121-145`; `layout/Shell.tsx:18-28`; `components/AgentDock.tsx:46-75` | Board notice "Agent run started on <branch> in an isolated worktree (branch created)." and the dock opens on the Chat tab with the recorded conversation | None | 0029 | If the dock was closed on a narrow screen it opens as a sheet that covers the board (`docs/design/workflow-board.md` section 1). Notice and dock both announce the same event. |
| 3.4 | Streaming | "Is it doing something?" | `components/agent/AgentActivity.tsx`, `ToolCalls.tsx`; dock header status `AgentDock.tsx:43` | Collapsible tool calls, streamed text, header "Working · <provider>" | Stop if wrong | 0041, 0042 | The status words "Working / Ready / Setup needed" live only in the dock; Home's Current agent card shows `running|waiting|done` pill only from data it can derive (`docs/design/home-now.md`, data table); `failed` is documented as not derivable. Not verified in code. |
| 3.5 | Agent asks a question | "Answer so it can continue" | `components/agent/ToolCalls.tsx:18,44`; `QuestionCard.tsx:35-46` | Card "The agent asks a question" under the running call, "Submit answer" | Answer | 0044 | WRONG PLACE: the question appears only in the dock, nothing on Home or the Board says "an agent is waiting for you". Works for opencode runs only; Claude Code runs cannot be answered (ADR-0044 consequence 6). |
| 3.6 | Run fails | "What went wrong, what now?" | `AgentDock.tsx:95` (`state.error`); ADR-0043: failed runs leave the task In Progress | A red line at the top of the dock; the board card is unchanged | Retry or inspect | 0043, 0047 | DEAD: no Retry on the card; the failure is invisible from Home and Board unless the dock is open. Provider-missing errors point to Settings only through text. |
| 3.7 | Run settles | "It is ready for me" | Local task moves to In Review automatically (ADR-0043); dock shows "N proposed change(s)" and tab badge (`AgentDock.tsx:105-111`) | Card in the In Review column; Home "Review queue" count; rail Changes badge | Go review | 0043 | No notification besides counters. Two meanings of "Changes" (dock tab, rail page) and of "review" (see section 3). |
| 3.8 | Comment back | "Not quite, fix X" | `components/TaskReviewComment.tsx:22-34` inside the detail panel; `lib/taskComment.ts:7-9` | Label "Review comment", placeholder "Ask for a change. The agent runs again in this worktree and the task goes back to In Progress.", "Send to agent" | Write | `docs/workflow.md` step 5.1 | WRONG PLACE: lives on the Board detail, not next to the diff in Changes. Local tasks only. |

### W4. I review it (scope, Changes, Structure, analysis, comment, merge or PR)

```mermaid
flowchart TD
    R[(In Review card)] -->|Review| C[/changes: scoped to the task worktree/]
    R -->|Analyse run| A[/analysis: that task's conversation/]
    TB[Topbar review selector] -->|pick branch/worktree| C
    C --> S[/structure: matrix, inspector, Analysis/]
    C -->|need changes| M[Board detail: Review comment] --> W3[(In Progress)]
    C -->|OK, local| MG[Card: Merge and close]
    C -->|OK, forge| PR[Open pull request on the forge]
    MG --> D[(Done)]
```

| # | Step | Intent | Where today | What the user sees | Decision | ADR | Friction |
|---|---|---|---|---|---|---|---|
| 4.1 | Start the review | "Look at what the agent did" | (a) Board card "Review" `TaskCardButtons.tsx:39-47`; (b) detail "Review changes" `TaskDetailActions.tsx:53-62`; (c) topbar selector `layout/ReviewSelector.tsx:73-95`; (d) Home "Review" per patch `components/now/ReviewCard.tsx:35-40`; (e) Home "Open worktree diff" `components/now/CurrentTaskCard.tsx:78`; (f) Home "Review queue > Review" (`ReviewQueueCard.tsx:45`); (g) drop on the Review column (`docs/workflow.md`, STATUS #98); (h) Settings > Agents session title link `components/SessionList.tsx:55` | Seven to eight ways in | Which one | 0043, #98 | DUP, DEAD and JARGON. (d) and (e) append `?patch=` / `?worktree=` (`pages/now/model.ts:97-99`) but no page reads them: `ChangesPage` has no search-param code and only `SessionAnalysisPage` calls `useSearchParams` (grep, not run). (f) goes to `/tasks`, not to a review. Four verbs for one act: "Review", "Review changes", "Open change review" (`NowHeader.tsx:29`), "Open full review" (`ChangeBriefPanel.tsx:77`). |
| 4.2 | Set the scope | "Show me that branch, not main" | `ReviewSelector.tsx:73-95`, `ReviewOptions.tsx:23-28`; `layout/reviewModel.ts:21-28` | A branch pill with the current branch, a "review" badge when scoped; menu title "Compare a branch", groups "Main checkout", "Task worktrees", "Worktrees", "Branches", each with "+N ahead" and a "Delete" button | Pick; later switch back | 0043, 0049 | HIDDEN + JARGON: the pill looks like a branch label, not a mode switch; the only whole-app state change ("every page now shows a different checkout") is a small badge. Hidden entirely when there are no options (`:50`). Delete branch sits in the same menu as the selection (CHOICES, risk). The design asked for a teal bar when scoped (`docs/design/workflow-board.md` section 3); not verified in code. |
| 4.3 | Read the change | "What changed?" | `/changes`, `pages/ChangesPage.tsx:32-127` | Header pills ("N files", "+a", "-d"); Files panel with List/Tree toggle, base/head footer; diff; "Change brief" column with intent, risk, changed/impacted cells, tag counts, checks | Select files, read | 0007, 0049-changes-tree | CHOICES: three columns and a header strip repeat counts (file count appears 3 times). DEAD: `showActions` renders "Apply patch", "Revert" and "Ask agent", all permanently disabled with "Read-only prototype" titles (`ChangesPage.tsx:123`, `components/brief/BriefActions.tsx:4-27`). The page has no comment box, merge or PR control. |
| 4.4 | Understand the shape | "What does this touch?" | `/structure`, `pages/StructurePage.tsx:36-125`; `components/AnalysisSection.tsx:9-46` | Title "The shape of the change", Matrix/Table toggle, "Structure matrix" with 2 pills, legend, cell inspector, collapsed "Analysis" panel | Select a cell; open Analysis | 0002, 0033, 0039 | JARGON: "cells", "symbols", "d1/d2", "generation" (`:110`) and a footer "click a cell to open /code" (a route path as UI text, `:111`). Analysis (signed delta, cycles) is collapsed under the matrix; Home's "Model health" card shows similar counts (DUP). |
| 4.5 | Inspect the run | "How did the agent get there?" | Board "Analyse run" `TaskDetailActions.tsx:63-70`; `SessionList` "Analyser" `SessionList.tsx:59-64`; `/analysis` `pages/SessionAnalysisPage.tsx` | Canvas "Where the run went": tree of turns, tool batches, sub-agents, inspector | Select a node | 0027, 0028, 0046, 0048 | HIDDEN: not in the rail (ADR-0028). JARGON: "Analyser" is French inside an English UI (`SessionList.tsx:63`); "Analyse run" vs "Where the run went". |
| 4.6 | Send feedback | "Change this" | See 3.8 | Review comment in the Board detail | Write | `docs/workflow.md` 5.1 | WRONG PLACE (diff and comment are on different pages). Inline diff comments are out of scope per `docs/workflow.md`. |
| 4.7 | Integrate | "Ship it" | Local: card icon button "Merge and close" `TaskCardButtons.tsx:49-66`, or drop on Done (STATUS #98). Forge: link "Open pull request" `components/TaskDetail.tsx:69-73`, PR list `TaskPullRequests` | Local: an icon-only button with a branch-merge glyph. Forge: a link to the forge | Merge or open PR | 0016, 0050 | HIDDEN + DEAD END: merge is icon-only and only on the card; the Changes page, where the decision is made, offers nothing. `docs/workflow.md` step 6 says merge "Not started" while STATUS lists it as done (#98): the two documents disagree. After merging, whether the review scope returns to main is not determined. |

## 2. First-pages audit

Counting rules: a block is a visually separate panel, strip, form or popover trigger visible on first view with
default data and no interaction. A control is anything focusable. Counts are from the code listed in section 1;
shell counts are repeated on every route.

### 2.1 Home / Now (`/`, `pages/NowPage.tsx`)

Blocks on first view, loaded, idle: **8** (header, task bar, 6 cards), plus 0 to n parked chat cards under the
bar (`NowPage.tsx:72`). About **21 controls** in the page body, 4 to 8 more per parked chat. Numbered markers
1 to 6 on the cards (`CurrentAgentCard.tsx:21`, `NowGrid.tsx:3-5`) show the spec's order, which is invisible to
the user in two columns.

| # | Block / control (file:line) | Needed by | Verdict |
|---|---|---|---|
| H1 | Title "Pick the next task" or current task (`NowPage.tsx:55-64`) | W1.4 | keep |
| H2 | Link "Open change review" (`NowHeader.tsx:29`) | W4.1 | move to the review entry (see problem 3), or hide until a task is in review |
| H3 | Link "Tasks board" (`NowHeader.tsx:32`) | nav | remove: duplicates the rail |
| H4 | "Refreshing" spinner (`NowHeader.tsx:24`) | none | keep (transient) |
| B1 | Task bar: textarea + mode select + provider select + model select + context chip + status chip + gear + send = 8 controls (`TaskComposer.tsx:84-97`, `AgentControls.tsx:62-121`) | W2.1 | keep the textarea and send; hide provider/model/mode/context behind the gear until needed; remove the disabled mode and context chips on Home |
| B2 | Parked chat cards, each with Open and Archive (`NowChatCards*`) | W3 resume | keep, but only when non-empty (already conditional) |
| C1 | Card 1 "Current agent": provider, task, trust, turns, pill, "last activity", "Open conversation"; empty: "No agent run yet." + "Open dock" (`CurrentAgentCard.tsx:43-101`) | W3.4 | keep when running; hide when no run (empty card adds nothing); drop "Trust" and "Turns" |
| C2 | Card 2 "Current task": key, title, pill, Milestone, Branch, Worktree + Copy, two "not available yet" lines, "Open worktree diff" (`CurrentTaskCard.tsx:58-81`) | W3, W4.1 | keep when a task is in progress or in review; remove the two "not available yet" lines (`:75-76`) and Copy; hide when empty |
| C3 | Card 3 "Next task": key, title, labels, excerpt, "N more todo", Start work, "Open in board" (`NextTaskCard.tsx`) | W3.1 | keep (primary action when nothing runs) |
| C4 | Card 4 "To review": patches with Review + Apply, "checks: main checkout (worktree checks not available yet)" (`ReviewCard.tsx:14,90`) | W4.1 | merge with C5 into one "Needs you" block; remove the "not available yet" line; Review links currently ignore `?patch=` |
| C5 | Card 5 "Review queue": proposed tags, tasks in review, two "Review" links, "Queue empty" (`ReviewQueueCard.tsx:78-121`) | W4.1 | merge with C4 as above |
| C6 | Card 6 "Model health" (collapsed): pill with counts, cycles, impacted cells, warnings, "Full analysis" (`ModelHealthCard.tsx:56-119`) | W4.4 | move to Structure (it already has Analysis); hide on Home unless warnings exist |
| M | Numeric markers 1 to 6 (`now-marker`) | none | remove |

Visible "not available yet" strings: 3 (`CurrentTaskCard.tsx:75-76`, `ReviewCard.tsx:14`). Keep: 4 blocks (H1, B1,
C2/C3 conditional, merged review). Hide/move: C1 empty state, C6, B1 chips. Remove: H3, M, 3 stub lines.

### 2.2 Board / Tasks (`/tasks`, `pages/TasksPage.tsx`)

Blocks on first view: **8** (header, toolbar, forge connect row, 4 columns, detail panel), up to 6 more when
conditional (refresh status, CI error, warnings, action notice, create form, review error: `TasksPage.tsx:103-128`).
About **15 controls above the columns** (header 4, search + 4 source filters, 2 Connect buttons, refresh) and up
to 7 per card.

| # | Block / control (file:line) | Needed by | Verdict |
|---|---|---|---|
| T1 | Title "Board" (rail says "Tasks") (`TasksPage.tsx:57`) | nav | keep, but rename one of the two |
| T2 | Pill "N open" (`:60`) | none | remove: the column counts carry it |
| T3 | Refresh button + status (`:61`, `TaskRefresh.tsx`) | W3 | hide until a forge is connected |
| T4 | "Archived" toggle (`:62-69`) | rare | move into a column or filter menu |
| T5 | "New issue" (primary) (`:70-72`) | W2.7 | keep, but see problem 2 (duplicate of Home bar) |
| T6 | Search input (`:77-84`) | W2/W3 | keep |
| T7 | Source filter All / Local / GitHub / GitLab (`:85-97`) | rare | hide when only one source has tasks |
| T8 | "Connect GitHub" + "Connect GitLab" buttons, always visible (`:99-102`, `GitHubConnect.tsx:90-100`) | one-time setup | move to Settings > Project, or show only when a repo has a matching remote |
| T9 | Columns Todo / In Progress / In Review / Done with counts (`TaskBoard.tsx:39-84`) | W3, W4 | keep |
| T10 | Card: source glyph + "#n", "auto" tag, CI icon, open-on-forge icon, title, description, label chips, parent chip, progress, expand, then Delete/Archive/Trash, Review, Merge (icon), arrow (`TaskCard.tsx:63-120`, `TaskCardButtons.tsx:24-78`) | W3, W4 | keep title, number, labels, one primary action by column (Start / Review / Merge); move Delete/Archive/Trash into a menu; label the icon-only actions |
| T11 | Detail panel (placeholder "Select a card to see its brief and agent handoff", `:155-159`) | W3, W4 | keep as a side panel, but empty placeholder can go |
| T12 | Detail content: eyebrow "Task brief · source", id, context, three chips (branch, commit footer, "n/m criteria"), "Acceptance criteria", "Agent handoff" Read/Check/Rules, nesting, Chats, PRs, Review comment, PR links, 6 buttons (`TaskDetail.tsx:20-76`, `TaskDetailActions.tsx:24-83`) | W3, W4 | keep brief + actions; collapse "Agent handoff" (agent-facing, not user-facing); show "Review comment" first when In Review |

Keep: T1, T5, T6, T9, T10 (reduced), T12 (reduced). Move: T4, T8, row actions. Hide: T3, T7, T11 placeholder. Remove: T2.

### 2.3 Setup (`/setup`, `pages/SetupPage.tsx`)

Blocks on first view: **3 page blocks** (field with helper text, collapsed Details, Create bar), a "Found" card
after detection (4), "Reading the local setup status…" while loading. Controls: 1 input, Details summary,
Create. This page is already near the right size; its problem is the frame around it.

| # | Block / control (file:line) | Needed by | Verdict |
|---|---|---|---|
| S1 | Header "Create a project" (`SetupPage.tsx:106`) | W1.2b | keep; on first run say "Open your project" |
| S2 | Folder field "Project folder or GitHub URL", placeholder with both forms, helper "Paste a folder or a remote Pharo URL…" (`FolderField.tsx:67-95`) | W1.2b | keep field; shorten helper; Pharo/URL text goes to Details |
| S3 | Found card: name, "Found", "N repositories · languages" (`FoundCard.tsx`) | W1.2b | keep |
| S4 | Details disclosure: name, plugins, "Refine by chat" (`SetupDetails.tsx`, `ChatForm.tsx:12`) | W1.3 | keep collapsed |
| S5 | Extra permissions (only when required) (`SetupPage.tsx:142-148`) | W1.3 | keep (conditional) |
| S6 | Create bar: button + note "Writes .fluid-coding/project.json, updates the index and opens the map." (`ApplyBar.tsx:12-23`) | W1.2b | keep button; remove the file-path note from the default view; fix "map" |
| S7 | Success notice "Project X is active. Opening the map…" + "Go now" (`SetupPage.tsx:155-165`) | W1.2b | keep, fix copy |
| F | The whole shell around it: rail (8), open dock with welcome + composer, status bar | none | hide until a project exists (see problem 5) |

### 2.4 Shell (every route; `layout/Shell.tsx:30-52`)

Blocks: **4** (topbar, rail, dock, status bar). About **40 controls** on first view at 1440 px with the dock open.

| # | Block / control (file:line) | Needed by | Verdict |
|---|---|---|---|
| Sh1 | Project switcher (owner / name, chevron; menu: Projects, "Create a new project") (`ProjectSwitcher.tsx:37-76`) | W1.6 | keep |
| Sh2 | Forge logo link (`ForgeLink.tsx`) | none | hide (move to Settings > Project) |
| Sh3 | Review selector: branch pill, "review" badge, menu with 4 groups and per-row Delete (`ReviewSelector.tsx:71-95`, `ReviewOptions.tsx`) | W4.2 | keep, but make scope visible and move Delete out of this menu |
| Sh4 | Dock toggle, icon only (`DockToggle.tsx`) | W2, W3 | keep, label it |
| R1 | Rail Now / Structure / Code / Changes (red count) / Tags (violet count) / Tasks (`NavRail.tsx:19-34`) | nav | keep Now, Tasks, Changes, Structure; hide Code and Tags until used (Tags only matters with proposals) |
| R2 | Rail bottom Teams, Settings, and text "v0 · local" (`NavRail.tsx:37-40,71-73`) | rare | hide Teams (no workflow uses it); keep Settings; remove "v0 · local" |
| D1 | Dock header: "Fluid Agent" + "Ready · <label>", New conversation, Expand, Close (`DockHeader.tsx:16-33`) | W2, W3 | keep |
| D2 | Dock tabs Chat / Changes (count) / History (count) (`AgentDock.tsx:85-93`) | W3, W4 | keep Chat and History; merge dock "Changes" into the Changes page |
| D3 | Welcome "What are we building?" (`ChatWelcome.tsx`) | W2.8 | keep, make it the "ask a question" home |
| D4 | Dock composer: textarea, attach input + button, mode, provider, model, context chip, gear, send (`AgentRunForm.tsx`, `AttachControl.tsx:33-45`) | W2.8 | keep textarea + send; hide attach and chips behind the gear |
| D5 | Dock footer "Context stays in this workspace" + "Configure" (links to `/agents`, which redirects to `/settings/agents`, `App.tsx:56`, `AgentDock.tsx:141`) | rare | remove (duplicates the gear's "More settings") |
| St1 | Status dot "service" + facts popover (Mode, Source, Generation, Status, Service, Contract, Project, Projects, Symbols, Cells, Layers, Domains, Tags, Tasks, Index warnings, "Reconfigure this project") (`StatusBarView.tsx:40-82`, `layout/statusModel.ts:51-73`) | W1.7 | hide the 12 internal facts; keep a dot and a warnings count |
| St2 | "Pair other device" (`PairButton.tsx:26`) | rare | move to Settings |

## 3. Vocabulary

| Concept | Terms the UI uses today (file:line) | Proposed single term |
|---|---|---|
| The landing page | "Now" in rail (`NavRail.tsx:21`), "Home" in docs and code comments, titles "Pick the next task" / current task (`NowPage.tsx:59`), "Back to Now" (`NowHeader.tsx:19`) | Home (route `/`, label "Home"); "Back" in chat |
| A unit of work | "Task" (rail "Tasks", "Create task", `TaskDraftCard.tsx:46`), "issue" ("New issue", `TasksPage.tsx:71`; "Create issues"), "card", "brief" ("Task brief", `TaskDetail.tsx:24`), "Outcome" (form field, `TaskCreateForm.tsx:48`), "local:14" vs "#14" | Task, everywhere in the UI; "issue" only for text that names the forge's object ("Open issue on github", `TaskCard.tsx:29`) |
| The task screen | Rail "Tasks", page title "Board" (`TasksPage.tsx:57`), Home "Tasks board" and "Open in board" | Board (rail and title) |
| Status names | "Todo / In Progress / In Review / Done / Archived" (`packages/contracts/src/tasks.ts:14-20`), "doing" in the drop model (`lib/taskDrop.ts:19`), "Review" as a column verb | Todo, In progress, In review, Done |
| Isolated copy of the code for a task | "worktree" (Current task, Start work notice), "branch" ("Copy branch", `TaskDetailActions.tsx:34`), "task branch", "checkout" ("Main checkout") | Workspace copy only if user testing shows "worktree" is opaque; otherwise "worktree" in details and "branch" in headlines; never both in one sentence |
| What the topbar selector does | Aria "Review target", menu "Compare a branch" (`ReviewSelector.tsx:77,85`), badge "review", state "Reviewing", `ADR-0043` "review target" | Reviewing: <branch> (label), menu "Review a branch" |
| Looking at a task's result | "Review" (card), "Review changes" (detail), "Open change review" (Home), "Open full review", "To review", "Review queue", "Tasks in review", "Review comment", "Analyse run", "Analyser" | Review (verb, one button on every surface); "Needs review" for the list; "Comment" for feedback |
| The code diff page | Rail "Changes", dock tab "Changes", Home card "To review", "Change brief" | Changes (page); dock tab renamed "Proposed edits" or removed |
| The matrix page | Rail "Structure", title "The shape of the change", "Structure matrix", setup copy "the map" (`ApplyBar.tsx:22`) | Structure; never "map" |
| The agent | "Fluid Agent" (dock, chat labels), "AI coding assistant" (aria, `AgentDock.tsx:78`), "AI chat panel" (`DockToggle.tsx:8`), "Agents are guests" page, "agent" vs provider names | Agent (UI), "Fluid Agent" only in the dock header |
| The side panel | "dock" (code, docs), "AI chat panel" (toggle), "assistant" (aria) | Agent panel |
| Where I type a goal | "task bar" (docs), "composer", "intake", "New task chat", "Describe a task…", "Explain with the agent" | Ask the agent (one label per surface: "Describe a task" on Home, "Ask a question" in the panel) |
| Chat history | "Chats" (task detail), "History" (dock tab), "parked chats" / "Back to now" (`TaskChats.tsx:62`, `NowChatCard.tsx`), "Archive" | Conversations |
| Permission level | "trust", "mode", "propose / edit / auto" (`AgentControls.tsx:43-47`) | Access: "Suggest only / Edit files / Auto" (needs confirmation, not decided here) |
| Parts of the project | "project", "workspace", "repo" (`ProjectSwitcher.tsx:44`), "checkout" | Project (switcher, setup); Repository for each folder |

## 4. Problems worth an A/B choice

### 1. Home does too many jobs

Evidence: audit 2.1 (8 blocks, 21 controls, 3 "not available yet" lines); `NowPage.tsx:99-127` mounts six cards
whose spec order is 1 to 6 (`docs/design/home-now.md`); Home is simultaneously a status page, a chat entry, a
review inbox and a health report. Header links "Tasks board" and "Open change review" duplicate the rail.

- **A. One-question Home ("What now?").** Show a single block chosen by state: running -> the run, waiting for me
  -> the review item, otherwise -> the next task with Start work; the task bar stays under it. Everything else
  (queue, model health) is reached by the rail. Trade-off: very approachable, but power users lose the overview
  and the server must pick the "one thing" reliably.
- **B. Same page, two tiers.** Keep the Now/Next split but cap it at three blocks: "Working" (agent + current
  task merged), "Needs you" (patches, tasks in review, proposed tags merged) and "Next" (next task); model health
  and stub lines go. Trade-off: keeps the overview and the existing cards' data, still shows three blocks and
  needs a merged card contract.

### 2. Where "ask a question" lives

Evidence: W2.1 (three inputs: `TaskComposer.tsx:59`, `AgentRunForm.tsx:41`, `TaskCreateForm.tsx:23`); Home and
dock are visible together and use the same `ChatField` for different jobs (ADR-0038; `Shell.tsx:15`); Home bar
only proposes issues (`TaskComposer.tsx:96`); Board "New issue" re-implements intake (`TasksPage.tsx:70`).

- **A. One input in the dock, with a mode.** Remove the Home bar and the Board chat; the dock composer gets two
  explicit intents, "Ask" and "Create a task", and Home/Board "New task" simply focus it. Trade-off: one
  mental model and one field; the dock must stay open (it already opens by default), and intake's streamed card
  moves into a narrow panel.
- **B. Two surfaces with different names and looks.** Home keeps a prominent "Describe a task" bar (creates
  issues only); the dock is renamed and restyled "Ask the agent" (questions and coding). The Board form loses its
  chat. Trade-off: the primary action stays on the landing page, but two fields remain and the visual
  distinction must be strong to stop users mixing them.

### 3. Where review starts

Evidence: W4.1 (eight entries; `?patch=` and `?worktree=` links ignored by `ChangesPage`; four verbs for one
act); topbar selector is a branch pill (`ReviewSelector.tsx:73-83`), card "Review" is a text button
(`TaskCardButtons.tsx:39`); the decision point (Changes) has no comment, merge or PR control (`ChangesPage.tsx:123`
is disabled stubs).

- **A. Review begins on the task.** The only entry is a single "Review" button on the card, Home item and detail;
  it opens Changes scoped to that task, with a "Reviewing task #14" bar carrying Comment, Merge/Open PR and Back.
  The topbar selector is demoted to "Compare any branch" in a menu. Trade-off: matches the user's mental model
  (a task, not a branch); free-branch review becomes a second-class path.
- **B. Review begins from a scope switch.** Keep the topbar as the one place that sets scope, but make it a
  visible mode ("Reviewing: 14-fix-login", with exit), and every "Review" button simply sets it and navigates.
  Changes gets the same action bar. Trade-off: one consistent global state for all pages (Structure, analysis),
  at the cost of an extra global concept to teach.

### 4. Navigation rail versus workflow stages

Evidence: rail items Now, Structure, Code, Changes, Tags, Tasks, Teams, Settings (`NavRail.tsx:19-40`) are
object types, while the workflows are Describe, Work, Review, Merge; session analysis is outside the rail
(ADR-0028); Tags and Teams have no step in W1 to W4 (Tags only through "proposed" counts, ADR-0004).

- **A. Stage rail.** Rail = Home, Board, Review (Changes + Structure + analysis as tabs of one page), Settings;
  Code, Tags and Teams move under Settings or a "More" item. Trade-off: the rail now tells the story and has four
  entries; Structure and Code lose one-click access and tabs must carry the scoped state.
- **B. Keep the object rail, mark the path.** Keep all pages, but group them ("Work": Home, Board; "Inspect":
  Changes, Structure, Code; "Manage": Tags, Teams, Settings), show only counters that need action, and hide
  Code/Tags/Teams until the project has data for them. Trade-off: no re-learning for current users and no
  page merge work; the rail is still about nine items and approachability gains are smaller.

### 5. First-run setup versus an empty project

Evidence: W1.2b (`/setup` inside the full Shell, rail and dock visible, `App.tsx:46-60`); setup copy "opens the
map" (`ApplyBar.tsx:22`); after Create the user lands on Home with empty cards ("No agent run yet.", "Nothing in
todo.", `CurrentAgentCard.tsx:46`, `NextTaskCard.tsx:35`); Welcome says "Welcome back" with no projects
(`WelcomePage.tsx:33`).

- **A. Setup as a standalone first screen, then a guided empty Home.** `/setup` and `/welcome` render without
  the shell (one centred card, like Welcome), and a new project's Home shows one checklist: "Connect an agent",
  "Describe your first task" (the bar), "Start work". Trade-off: strongest first impression and fewer wrong
  clicks; adds a state to Home and a tracked "first task done" flag.
- **B. Open straight into the project, setup inline.** If the launch directory is detected, skip the form: create
  the project with defaults and open Home, with a banner "Project <name> created. Change" linking to the
  details. Trade-off: zero decisions to start; writes `.fluid-coding/project.json` before explicit consent,
  which conflicts with ADR-0015 ("nothing is written before Apply") and `docs/setup.md`.

### 6. Review decisions are spread across Board, Changes and the dock

Evidence: comment on the Board detail (`TaskReviewComment.tsx`), merge icon on the card
(`TaskCardButtons.tsx:49-66`), patch apply in the dock (`AgentDock.tsx:123-131`), disabled stubs on Changes
(`BriefActions.tsx`), PR as a link in the detail (`TaskDetail.tsx:69-73`). A single decision ("accept this work")
has four homes.

- **A. A decision bar on Changes.** Add one sticky bar to Changes with Comment, Merge (local) or Open PR (forge),
  and Discard; remove the disabled stubs; the Board card keeps only a "Review" button. Trade-off: one place for
  the end of the loop; Changes becomes task-aware and needs the task context from the review target.
- **B. Decide from the Board only.** Keep Changes read-only and make the In Review detail panel the "decision
  panel" (Comment, Merge, PR, Discard) with a link back to the diff; put a "Back to <task>" button on Changes.
  Trade-off: no change to Changes, but the user moves between two pages to read and to decide, which is the
  current friction.

### 7. Chrome that exposes internals

Evidence: status popover with 12 internal facts (`layout/statusModel.ts:51-73`); 8 chat controls per field
(`AgentControls.tsx:59-122`); "Task brief" with Read/Check/Rules (`TaskDetail.tsx:46-60`); route path in UI text
("click a cell to open /code", `StructurePage.tsx:111`); ids such as "local:14", `generation`.

- **A. Progressive disclosure by default.** Every surface shows the minimum (textarea and send; dot and
  warnings; brief and actions) and one "Details" disclosure reveals the rest, as `/setup` already does
  (`SetupDetails.tsx`). Trade-off: consistent and cheap to build; some settings need an extra click.
- **B. An Easy / Expert switch in General settings.** Expert keeps today's density, Easy hides providers,
  trust, facts and handoff. Trade-off: users choose their level and screenshots stay stable; two UIs to test and
  a risk that defaults decide who ever sees the full tool.

## 5. Not determined

- Whether any surface shows autowork activity (queue, next pick) beyond the "auto" tag on todo cards.
- Whether Home's Current agent card can display `failed` (spec says it cannot; code not traced beyond the card).
- Whether the review scope resets to main after a merge or drop on Done.
- Whether the teal "scoped" bar from `docs/design/workflow-board.md` section 3 exists in `styles.css`.
- Real first-view counts at 1440 px (counts above are from the code, not from a running app).
- `?patch=` / `?worktree=` handling by `ChangesPage` was checked by search only (no other file under `pages/`
  or `components/` reads `location.search`).

## 6. Decisions (2026-11-30)

Chosen by the user from the mockups `approach-home-mockup.html`, `approach-review-mockup.html` and
`approach-shell-mockup.html`. Each choice becomes one implementation sub-issue of #172.

| # | Problem | Choice | Note |
|---|---|---|---|
| 1 | Home does too many jobs | **B**: three blocks, Working, Needs you, Next | Model health and "not available yet" lines leave Home |
| 2 | Where "ask a question" lives | **A**: one input in the agent panel with Ask / Create a task | Home and Board "New task" focus it; the Home bar and Board chat go |
| 3 | Where review starts | **A**: one "Review" button on the task, "Reviewing #N" bar | Needs an ADR-0043 amendment: the topbar selector becomes "Review a branch" in a menu |
| 4 | Rail versus workflow stages | **A**: stage rail Home, Board, Review, Settings; Code, Tags, Teams under More | Review = Changes, Structure, analysis as tabs; covers #158 wave 2 "page hierarchy" |
| 5 | First run versus empty project | **A**: standalone setup, then a "Get started" checklist on Home | Keeps ADR-0015 (nothing written before Apply) |
| 6 | Review decisions are spread | **A**: one decision bar on Changes (Comment, Merge or Open PR, Discard) | Goes with 3A and 4A; the disabled stubs go |
| 7 | Chrome that exposes internals | **A**: progressive "Details" disclosure on every surface | No Easy / Expert switch |

Problem 1 B keeps no Home chat bar: the bar is removed by choice 2 A, and "New task" focuses the agent panel.
