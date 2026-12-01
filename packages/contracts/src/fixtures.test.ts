import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  agentRequestSchema,
  attachPathRequestSchema,
  attachmentRefSchema,
  chatTurnSchema,
  changeBriefSchema,
  changesResponseSchema,
  changeTreeNodeSchema,
  chatSessionListSchema,
  chatSessionSchema,
  codeMatrixSchema,
  impactSchema,
  modelAnalysisResponseSchema,
  modelAnalysisSchema,
  nowSchema,
  sessionTraceSchema,
  tagAssignmentSchema,
  taskDropRequestSchema,
  taskDropResponseSchema,
  taskIntakeReplySchema,
  taskIntakeRequestSchema,
  taskIntakeStartSchema,
  taskQuery,
  taskPath,
  taskSchema,
  taskWarningSchema,
} from './index';

// Shared with the Rust tests. One coherent workspace: same cells, symbols and
// tag ids across all four files. Update them together with the Rust structs.
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

function loadFixture(name: string): unknown {
  return JSON.parse(readFileSync(resolve(fixtureDir, name), 'utf8')) as unknown;
}

describe('matrix fixture', () => {
  it('parses and keeps cells, symbols and edges coherent', () => {
    const matrix = codeMatrixSchema.parse(loadFixture('matrix.json'));
    const cellIds = new Set(matrix.cells.map((cell) => cell.id));

    expect(matrix.generation).toBe('7f3c1a9e-42');
    expect(matrix.cells).toHaveLength(matrix.layers.length * matrix.domains.length);
    expect(cellIds.size).toBe(matrix.cells.length);

    for (const cell of matrix.cells) {
      expect(cell.id).toBe(`${cell.layer}:${cell.domain}`);
      expect(cell.symbolKeys).toHaveLength(cell.size);
    }
    for (const edge of matrix.edges) {
      expect(cellIds.has(edge.from)).toBe(true);
      expect(cellIds.has(edge.to)).toBe(true);
    }
    expect(matrix.stats?.symbols).toBe(15);
    expect(matrix.warnings).toEqual([]);
  });
});

describe('impact fixture', () => {
  it('parses a working tree with a null head', () => {
    const impact = impactSchema.parse(loadFixture('impact.json'));

    expect(impact.head).toBeNull();
    expect(impact.changedCells).toEqual(['business:codegraph']);
    expect(impact.impactedCells.every((cell) => cell.distance > 0)).toBe(true);
  });

  it('treats a missing head as a working tree', () => {
    const impact = impactSchema.parse({ base: 'main', changedCells: [] });
    expect(impact.head).toBeNull();
  });
});

describe('tags fixture', () => {
  it('parses accepted and proposed assignments', () => {
    const tags = tagAssignmentSchema.array().parse(loadFixture('tags.json'));

    expect(tags.some((tag) => tag.status === 'accepted')).toBe(true);
    expect(tags.some((tag) => tag.status === 'proposed')).toBe(true);
    for (const tag of tags) {
      expect(tag.version).toBe(1);
      expect(tag.target.key.length).toBeGreaterThan(0);
    }
  });
});

describe('change brief fixture', () => {
  it('parses the deterministic facts', () => {
    const brief = changeBriefSchema.parse(loadFixture('change-brief.json'));

    expect(brief.head).toBeNull();
    expect(brief.files[0]?.path).toBe('src/codegraph/SymbolLinker.ts');
    expect(brief.symbols.changed[0]?.key).toBe('src/codegraph/SymbolLinker.ts#SymbolLinker');
    expect(brief.checks.some((check) => check.status === 'warn')).toBe(true);
    expect(brief.risk.level).toBe('medium');
    expect(brief.risk.factors.length).toBeGreaterThan(0);
  });

  it('stays consistent with the matrix, impact and tags fixtures', () => {
    const matrix = codeMatrixSchema.parse(loadFixture('matrix.json'));
    const impact = impactSchema.parse(loadFixture('impact.json'));
    const tags = tagAssignmentSchema.array().parse(loadFixture('tags.json'));
    const brief = changeBriefSchema.parse(loadFixture('change-brief.json'));

    const cellIds = new Set(matrix.cells.map((cell) => cell.id));
    const symbolKeys = new Set(matrix.cells.flatMap((cell) => cell.symbolKeys));
    const tagIds = new Set(tags.map((tag) => tag.id));

    expect(impact.changedCells).toEqual(brief.cells.changed);
    expect(impact.impactedCells).toEqual(brief.cells.impacted);
    expect(new Set(impact.changedFiles)).toEqual(new Set(brief.files.map((file) => file.path)));

    for (const cell of [...brief.cells.changed, ...brief.cells.impacted.map((entry) => entry.id)]) {
      expect(cellIds.has(cell)).toBe(true);
    }
    for (const symbol of brief.symbols.changed) {
      expect(symbolKeys.has(symbol.key)).toBe(true);
    }
    for (const id of [...brief.tags.touched, ...brief.tags.proposed, ...brief.tags.orphaned]) {
      expect(tagIds.has(id)).toBe(true);
    }
  });
});

describe('changes response fixture', () => {
  it('parses both modes from the same shared answer as the Rust contract', () => {
    const response = changesResponseSchema.parse(loadFixture('changes-response.json'));
    expect(response.files[0]?.path).toBe('repo/src/a/b/one.ts');
    expect(response.tree[0]?.label).toBe('repo/src/a/b/');
    expect(response.tree[0]?.children[0]?.status).toBe('modified');
    expect(response.files).toHaveLength(response.tree[0]?.files ?? 0);
  });
});

describe('change tree fixture', () => {
  it('parses the tree shaped by the Rust core', () => {
    const tree = changeTreeNodeSchema.array().parse(loadFixture('change-tree.json'));

    expect(tree).toHaveLength(1);
    expect(tree[0]?.label).toBe('repo/src/a/b/');
    expect(tree[0]?.files).toBe(2);
    expect(tree[0]?.children.map((child) => child.path)).toEqual([
      'repo/src/a/b/one.ts',
      'repo/src/a/b/two.ts',
    ]);
  });
});

describe('tasks fixture', () => {
  it('parses local, GitHub and GitLab issues on one board', () => {
    const tasks = taskSchema.array().parse(loadFixture('tasks.json'));

    expect(tasks).toHaveLength(5);
    expect(tasks.find((task) => task.key === 'local:14')?.status).toBe('archived');
    expect(new Set(tasks.map((task) => task.source))).toEqual(new Set(['local', 'github', 'gitlab']));
    expect(tasks.find((task) => task.key === 'local:13')?.parent).toBe('local:12');
    expect(tasks.every((task) => task.version === 1)).toBe(true);
  });

  it('parses the task warnings fixture shared with Rust', () => {
    const warnings = taskWarningSchema.array().parse(loadFixture('task-warnings.json'));

    expect(warnings).toHaveLength(2);
    expect(warnings[0]?.path).toBe('.claude/issues/1-demo-videos.md');
  });

  it('builds a query string and encodes task keys', () => {
    expect(
      taskQuery({ statuses: ['todo', 'in_review'], source: 'github', labels: ['p0'] }),
    ).toBe('?statuses=todo%2Cin_review&source=github&labels=p0');
    expect(taskPath('github:badetitou/fluid#88')).toBe('github%3Abadetitou%2Ffluid%2388');
  });
});

describe('task nesting fixture', () => {
  it('reads the derived children and parent fields shared with Rust', () => {
    const tasks = taskSchema.array().parse(loadFixture('tasks.json'));
    const parent = tasks.find((task) => task.key === 'local:12');
    const child = tasks.find((task) => task.key === 'local:13');
    expect(parent?.childCounts).toEqual({ total: 1, done: 0, inProgress: 0 });
    expect(parent?.childItems?.[0]?.key).toBe('local:13');
    expect(child?.parentTitle).toBe('Add task tracking to fluid-coding');
    expect(child?.parentStatus).toBe('in_progress');
    expect(tasks[2]?.childItems).toBeUndefined();
  });
});

describe('task drop fixture', () => {
  it('parses the drop request and the started response shared with Rust', () => {
    const fixture = loadFixture('task-drop.json') as Record<string, unknown>;
    const request = taskDropRequestSchema.parse(fixture.request);
    const response = taskDropResponseSchema.parse(fixture.response);

    expect(request.column).toBe('doing');
    expect(response.action).toBe('start');
    expect(response.started?.conversationId).toBe('chat-7');
    expect(response.task.status).toBe('in_progress');
  });
});

describe('task intake fixture', () => {
  it('starts a durable run and settles it with the same parsed reply as Rust', () => {
    const fixture = loadFixture('task-intake.json') as Record<string, unknown>;
    const request = taskIntakeRequestSchema.parse(fixture.request);
    const start = taskIntakeStartSchema.parse(fixture.start);
    const reply = taskIntakeReplySchema.parse(fixture.reply);

    expect(request.messages[0]).toMatchObject({ role: 'user' });
    const followUp = taskIntakeRequestSchema.parse(fixture.followUp);
    expect(followUp.conversationId).toBe(start.conversationId);
    expect(followUp.messages).toHaveLength(3);
    expect(start.conversationId).toMatch(/^chat-/);
    expect(start.agent).toBe('fluid');
    expect(reply.draft?.subtasks).toEqual(['Add button', 'Test export']);
    const questionReply = taskIntakeReplySchema.parse(fixture.questionReply);
    expect(questionReply.questions?.[0]?.items.map((entry) => entry.key)).toEqual(['screen', 'format']);
    expect(questionReply.questions?.[0]?.items[0]?.custom).toBe(true);
    expect(questionReply.draft).toBeNull();
    expect(questionReply.set).toBeNull();
  });
});

describe('chat sessions fixture', () => {
  it('parses durable conversation turns', () => {
    const sessions = chatSessionSchema.array().parse(loadFixture('chat-sessions.json'));
    expect(sessions[0]?.turns[0]?.prompt).toBe('Review the parser changes');
    expect(sessions[0]?.trust).toBe('task');
  });

  it('parses the shared summary list with its running flag and run state', () => {
    const summaries = chatSessionListSchema.parse(loadFixture('chat-session-summaries.json'));
    expect(summaries.map((item) => item.running)).toEqual([true, true, false, false, false]);
    expect(summaries.map((item) => item.runState)).toEqual(['running', 'waiting', 'failed', 'idle', 'idle']);
  });
});

describe('session graph fixture', () => {
  it('parses the parent session, nested subagent, tool batch and error span', () => {
    const trace = sessionTraceSchema.parse(loadFixture('session-graph.json'));
    const tools = trace.spans.filter((span) => span.operation === 'execute_tool');

    expect(trace.sessions.map((session) => session.id)).toEqual(['chat-42', 'agent-7']);
    expect(tools.map((span) => span.toolName)).toEqual(['read_file', 'grep', 'read_file']);
    expect(trace.spans.find((span) => span.errorType === 'tool_error')?.operation).toBe(
      'exception',
    );
    expect(trace.spans.every((span) => span.contentRef === null)).toBe(true);
  });
});

describe('model analysis fixture', () => {
  it('parses and stays internally coherent', () => {
    const analysis = modelAnalysisSchema.parse(loadFixture('model-analysis.json'));
    const ranked = analysis.degrees.map((row) => row.total);

    expect(analysis.cycles).toHaveLength(1);
    expect(analysis.cyclicEntities).toBe(analysis.cycles.flat().length);
    expect(analysis.selfCallCount).toBe(analysis.selfCalls.length);
    expect(ranked).toEqual([...ranked].sort((a, b) => b - a));
    for (const row of analysis.degrees) expect(row.total).toBe(row.incoming + row.outgoing);
    expect(analysis.unusedCount).toBeGreaterThanOrEqual(analysis.unused.length);
  });

  it('carries a baseline and signed deltas on the response', () => {
    const response = modelAnalysisResponseSchema.parse(loadFixture('model-analysis.json'));

    expect(response.baseline).toEqual({ source: 'head', ref: 'HEAD', note: null });
    expect(response.delta).toEqual({
      cycles: 1,
      cyclicEntities: 2,
      selfCalls: 1,
      isolated: 1,
      entities: 1,
      relations: 1,
    });
    expect(
      modelAnalysisResponseSchema.safeParse({
        ...(loadFixture('model-analysis.json') as Record<string, unknown>),
        delta: { ...response.delta, cycles: 1.5 },
      }).success,
    ).toBe(false);
  });

  it('rejects a one-entity cycle and a negative count', () => {
    const base = loadFixture('model-analysis.json') as Record<string, unknown>;
    expect(modelAnalysisSchema.safeParse({ ...base, cycles: [['a']] }).success).toBe(false);
    expect(modelAnalysisSchema.safeParse({ ...base, unusedCount: -1 }).success).toBe(false);
  });
});

describe('now fixture', () => {
  it('parses and links the agent, its task and the pending patch', () => {
    const now = nowSchema.parse(loadFixture('now.json'));

    expect(now.currentAgent?.taskKey).toBe(now.currentTask?.key);
    expect(now.currentAgent?.status).toBe('waiting');
    expect(now.toReview.patches.items[0]?.taskKey).toBe(now.currentTask?.key);
    expect(now.nextTask?.key).not.toBe(now.currentTask?.key);
    expect(now.reviewQueue.proposedTags.count).toBe(now.reviewQueue.proposedTags.items.length);
    expect(now.modelHealth?.generation).toBe('real:model-fixture');
    expect(now.modelHealth?.impactedCells.items).toHaveLength(2);
    expect(now.modelHealth?.cycles.count).toBe(0);
    expect(now.errors).toEqual([]);
  });
});

describe('attachments fixture', () => {
  it('parses the chat request and each reference in the shared fixture', () => {
    const fixture = loadFixture('attachments.json') as {
      request: unknown;
      statuses: { status: string }[];
    };
    const request = agentRequestSchema.parse(fixture.request);
    expect(request.attachments).toHaveLength(3);
    for (const attachment of request.attachments) {
      expect(attachmentRefSchema.parse(attachment).absolutePath.startsWith('/')).toBe(true);
    }
    expect(fixture.statuses.map((entry) => entry.status)).toEqual([
      'ready',
      'unsupported',
      'missing',
      'unreadable',
    ]);
  });
});

describe('attachments fixture: attach route and stored turn', () => {
  it('parses the attach request, its response and a stored turn with its chips', () => {
    const fixture = loadFixture('attachments.json') as {
      attachPath: unknown;
      attachResponse: unknown;
      turn: unknown;
    };
    expect(attachPathRequestSchema.parse(fixture.attachPath).path.startsWith('/')).toBe(true);
    expect(attachmentRefSchema.parse(fixture.attachResponse).status).toBe('ready');
    const turn = chatTurnSchema.parse(fixture.turn);
    expect(turn.attachments[0]?.status).toBe('ready');
  });
});
