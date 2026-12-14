import { nowSchema, type Now } from '@fluid-coding/contracts';

// Mock aggregate for `GET /api/now` in mock mode. Shaped like fixtures/contracts/now.json.
export const mockNow: Now = nowSchema.parse({
  fleet: {
    count: 1,
    items: [
      {
        sessionId: 'chat-parser-review',
        taskKey: 'local:12',
        title: 'Review the parser changes',
        model: 'fake',
        runState: 'waiting',
        questionPending: false,
        lastActivityAt: '2026-11-25T10:05:00Z',
      },
    ],
  },
  needsYou: {
    count: 2,
    items: [
      {
        kind: 'patch',
        patchId: 'edit-1',
        taskKey: 'local:12',
        summary: 'Tighten the parser',
        fileCount: 1,
        unblocks: 1,
        since: '2026-11-25T10:05:00Z',
      },
      {
        kind: 'taskInReview',
        taskKey: 'github:badetitou/fluid#88',
        title: 'Extract shared package for fluid-coding',
        unblocks: 0,
        since: '2026-11-25T09:20:00Z',
      },
    ],
  },
  currentAgent: {
    sessionId: 'chat-parser-review',
    title: 'Review the parser changes',
    provider: 'fake',
    taskKey: 'local:12',
    status: 'waiting',
    turnCount: 1,
    trust: 'task',
    startedAt: '2026-11-25T10:00:00Z',
    updatedAt: '2026-11-25T10:05:00Z',
  },
  currentTask: {
    key: 'local:12',
    title: 'Add task tracking to fluid-coding',
    status: 'in_progress',
    milestone: 'M1',
    branch: '12-add-task-tracking',
    worktree: '/work/.fluid-coding/worktrees/local-12-1a2b3c4d',
  },
  nextTask: {
    key: 'local:13',
    title: 'Wire task briefs to agent dock',
    source: 'local',
    milestone: 'M1',
    labels: ['agents'],
    bodyExcerpt: 'Hand a 10-line brief to the implementer.',
    moreTodo: 0,
  },
  toReview: {
    patches: {
      count: 1,
      items: [
        { id: 'edit-1', taskKey: 'local:12', branch: '12-add-task-tracking', summary: 'Tighten the parser', fileCount: 1 },
      ],
    },
  },
  reviewQueue: {
    inReviewTasks: { count: 0, items: [] },
  },
  warnings: { count: 1, items: ['unknown task status `parked` in .claude/issues/1-demo.md'] },
  modelHealth: {
    generation: 'real:model-fixture',
    cycles: { count: 0, items: [] },
    cyclicEntities: 0,
    selfCalls: 0,
    impactedCells: {
      count: 2,
      items: [
        { id: 'crates:index', distance: 1 },
        { id: 'apps:web', distance: 2 },
      ],
    },
    warnings: { count: 0, items: [] },
  },
  errors: [],
});
