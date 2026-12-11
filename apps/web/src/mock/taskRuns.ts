import type { ChatSessionSummary } from '@fluid-coding/contracts';

const ago = (ms: number) => new Date(Date.now() - ms).toISOString();
const step = (ms: number, kind: 'search' | 'edit' | 'other', label: string) => ({ at: ago(ms), kind, label });

/** Demo runs of the mock board: one running, one waiting, one finished, with model, counters and steps. */
export function mockSeedRuns(): ChatSessionSummary[] {
  const base = { turnCount: 3, agent: 'claude-code', lastRunTools: { total: 0, searches: 0, edits: 0 }, lastRunSteps: [] };
  return [
    {
      ...base, id: 'demo-run-12', title: 'Task tracking', taskKey: 'local:12', updatedAt: ago(4_000),
      running: true, runState: 'running', lastMessageTail: 'Reading the task model before wiring the routes.',
      lastRunStartedAt: ago(5 * 60_000 + 41_000), lastRunModel: 'claude-sonnet-5-5',
      lastRunTools: { total: 23, searches: 12, edits: 4 },
      lastRunSteps: [
        step(190_000, 'search', 'Grep "TaskStatus" in crates/fluid-core/src'),
        step(120_000, 'search', 'Read crates/fluid-core/src/tasks/model.rs'),
        step(75_000, 'edit', 'Edit apps/web/src/pages/Tasks.tsx: add the status filter and keep the selection when the list refreshes'),
        step(30_000, 'other', 'Run pnpm -r typecheck'),
        step(2_000, 'edit', 'Edit apps/web/src/lib/boardColumns.ts'),
      ],
    },
    {
      ...base, id: 'demo-run-13', title: 'Brief to dock', taskKey: 'local:13', updatedAt: ago(90_000),
      running: false, runState: 'waiting', lastMessageTail: 'Should the dock action replace the open conversation or start a new one?',
      lastRunStartedAt: ago(8 * 60_000), lastRunModel: 'claude-opus-4-5',
      lastRunTools: { total: 7, searches: 5, edits: 0 },
      lastRunSteps: [
        step(400_000, 'search', 'Read apps/web/src/components/AgentDock.tsx'),
        step(300_000, 'search', 'Grep "announceConversationHandoff"'),
        step(100_000, 'other', 'Ask: replace or start a new conversation?'),
      ],
    },
    {
      ...base, id: 'demo-run-88', title: 'Fluid review', taskKey: 'github:badetitou/fluid#88', updatedAt: ago(3 * 3_600_000),
      running: false, runState: 'idle', lastMessageTail: 'Done: the parser now reports the line of a bad status.',
      lastRunStartedAt: ago(3 * 3_600_000 + 600_000),
      lastRunTools: { total: 9, searches: 3, edits: 4 },
      lastRunSteps: [
        step(3 * 3_600_000 + 400_000, 'search', 'Read src/review/parse.ts'),
        step(3 * 3_600_000 + 200_000, 'edit', 'Edit src/review/parse.ts'),
        step(3 * 3_600_000 + 100_000, 'other', 'Run cargo test'),
      ],
    },
  ];
}
