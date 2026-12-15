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
  nowSchema,
  sessionTraceSchema,
  tokenUsageSchema,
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

// Shared with the Rust tests. Update the fixtures together with the Rust structs.
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

function loadFixture(name: string): unknown {
  return JSON.parse(readFileSync(resolve(fixtureDir, name), 'utf8')) as unknown;
}

describe('change brief fixture', () => {
  it('parses the deterministic facts', () => {
    const brief = changeBriefSchema.parse(loadFixture('change-brief.json'));

    expect(brief.head).toBeNull();
    expect(brief.files[0]?.path).toBe('src/codegraph/SymbolLinker.ts');
    expect(brief.checks.some((check) => check.status === 'pass')).toBe(true);
    expect(brief.risk.level).toBe('medium');
    expect(brief.risk.factors.length).toBeGreaterThan(0);
  });
});

describe('changes response fixture', () => {
  it('parses both modes from the same shared answer as the Rust contract', () => {
    const response = changesResponseSchema.parse(loadFixture('changes-response.json'));
    expect(response.files[0]?.path).toBe('src/a/b/one.ts');
    expect(response.tree[0]?.label).toBe('src/a/b/');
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

  it('carries usage, times and model on a settled turn, and omits them on an old one', () => {
    const [session] = chatSessionSchema.array().parse(loadFixture('chat-sessions.json'));
    const turn = session?.turns[0];
    expect(turn?.usage).toEqual({
      input: 1200,
      output: 340,
      cacheRead: 800,
      cacheWrite: 0,
      reasoningOutput: 0,
    });
    expect(turn?.startedAt).toBe('2026-11-25T10:01:00Z');
    expect(turn?.endedAt).toBe('2026-11-25T10:05:00Z');
    expect(turn?.tools[0]?.at).toBe('2026-11-25T10:02:00Z');
    expect(turn?.tools[0]?.endedAt).toBe('2026-11-25T10:02:09Z');
    expect(turn?.tools[1]?.endedAt).toBeUndefined();
    expect(turn?.model).toBe('claude-sonnet-5-5');
    expect(turn?.cost).toEqual({ currency: 'USD', amount: 0.00894 });
    const old = chatSessionSchema.parse({
      id: 'c', title: 't', createdAt: 'x', updatedAt: 'x', taskKey: 'k', agent: 'a', trust: 'task',
      turns: [{ prompt: 'p', agentSession: 's', messages: [], patches: [], narrative: null, createdAt: 'x' }],
    });
    expect(old.turns[0]?.usage).toBeUndefined();
    expect(old.turns[0]?.endedAt).toBeUndefined();
    expect(old.turns[0]?.cost).toBeUndefined();
  });

  it('parses the shared summary list with its running flag and run state', () => {
    const summaries = chatSessionListSchema.parse(loadFixture('chat-session-summaries.json'));
    expect(summaries.map((item) => item.running)).toEqual([true, true, false, false, false]);
    expect(summaries.map((item) => item.runState)).toEqual(['running', 'waiting', 'failed', 'idle', 'idle']);
    expect(summaries[0]?.lastRunModel).toBe('claude-sonnet-4-5');
    expect(summaries[0]?.lastRunTools).toEqual({ total: 6, searches: 3, edits: 2 });
    expect(summaries[0]?.lastRunSteps.map((step) => step.kind)).toEqual(['search', 'search', 'edit', 'edit', 'other']);
  });

  it('defaults the card fields when an older server omits them', () => {
    const [bare] = chatSessionListSchema.parse([{
      id: 'c', title: 't', updatedAt: 'x', taskKey: 'k', agent: 'a', turnCount: 0, running: false,
    }]);
    expect(bare?.lastRunModel).toBeUndefined();
    expect(bare?.lastRunTools).toEqual({ total: 0, searches: 0, edits: 0 });
    expect(bare?.lastRunSteps).toEqual([]);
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
    // The root span carries the gen_ai fields; the other spans predate them and default.
    expect(trace.spans[0]?.requestModel).toBe('claude-sonnet');
    expect(trace.spans[0]?.tokens).toMatchObject({ cacheWrite: 6, reasoningOutput: 12 });
    // Tokens stored before ADR-0085 omit the two counts and read as zero.
    expect(tokenUsageSchema.parse({ input: 1, output: 2, cacheRead: 3 })).toMatchObject({
      cacheWrite: 0,
      reasoningOutput: 0,
    });
    expect(trace.spans[0]?.finishReasons).toEqual(['stop']);
    expect(trace.spans[1]?.agentId).toBeNull();
    expect(trace.spans[0]?.cost).toEqual({ currency: 'USD', amount: 0.001842 });
    expect(trace.spans[1]?.cost).toBeNull();
    expect(trace.spans[1]?.finishReasons).toEqual([]);
  });
});

describe('now fixture', () => {
  it('parses and links the agent, its task and the pending patch', () => {
    const now = nowSchema.parse(loadFixture('now.json'));

    expect(now.currentAgent?.taskKey).toBe(now.currentTask?.key);
    expect(now.currentAgent?.status).toBe('waiting');
    expect(now.toReview.patches.items[0]?.taskKey).toBe(now.currentTask?.key);
    expect(now.nextTask?.key).not.toBe(now.currentTask?.key);
    expect(now.fleet.count).toBe(now.fleet.items.length);
    expect(now.fleet.items[0]?.sessionId).toBe(now.currentAgent?.sessionId);
    expect(now.fleet.items[0]?.runState).toBe('waiting');
    expect(now.fleet.items[0]?.cost).toEqual({ currency: 'USD', amount: 0.00894 });
    expect(now.needsYou.count).toBe(now.needsYou.items.length);
    expect(now.needsYou.items[0]).toMatchObject({ kind: 'patch', patchId: 'edit-1', unblocks: 1 });
    expect(now.needsYou.items[1]?.kind).toBe('taskInReview');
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
