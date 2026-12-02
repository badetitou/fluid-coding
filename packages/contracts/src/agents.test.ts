import { describe, expect, it } from 'vitest';
import {
  agentCliOutputSchema,
  attachmentRefSchema,
  chatTurnSchema,
  contextUsageSchema,
  agentPluginsSchema,
  agentRequestSchema,
  agentResponseSchema,
  agentRunStopSchema,
  answerQuestionResponseSchema,
  questionAnswerSchema,
  toolActivitySchema,
  chatSessionSchema,
  pluginManifestSchema,
  narrativePluginsSchema,
  narrativeRequestSchema,
  narrativeResponseSchema,
} from './agents';

const patch = {
  id: 'p1',
  taskKey: 'local:12',
  files: [
    {
      path: 'src/parser.ts',
      hunks: [{ oldStart: 1, oldLines: ['old'], newLines: ['new'] }],
      after: null,
    },
  ],
  summary: 'parser fix',
};

describe('attachments on agent requests', () => {
  it('defaults to no attachments and rejects a blank path or an unknown status', () => {
    const plain = agentRequestSchema.parse({ taskKey: 'chat', prompt: 'hi' });
    expect(plain.attachments).toEqual([]);
    const blank = agentRequestSchema.safeParse({
      taskKey: 'chat',
      prompt: 'hi',
      attachments: [{ id: 'a', name: 'x.pdf', absolutePath: ' ', mediaType: 'application/pdf' }],
    });
    expect(blank.success).toBe(false);
    expect(attachmentRefSchema.safeParse({ id: 'a', name: 'x.pdf', absolutePath: '/x.pdf', mediaType: 'application/pdf', status: 'lost' }).success).toBe(false);
  });

  it('refuses more attachments than one message may carry', () => {
    const one = { id: 'a', name: 'x.pdf', absolutePath: '/x.pdf', mediaType: 'application/pdf' };
    const tooMany = Array.from({ length: 11 }, (_, i) => ({ ...one, id: `a${i}` }));
    expect(agentRequestSchema.safeParse({ taskKey: 'chat', prompt: 'hi', attachments: tooMany }).success).toBe(false);
  });
});

describe('agentRequestSchema', () => {
  it('defaults to task mode with no files or brief', () => {
    const request = agentRequestSchema.parse({ taskKey: 'local:12', prompt: 'Fix the parser' });
    expect(request.trust).toBe('task');
    expect(request.files).toEqual([]);
    expect(request.brief).toBeUndefined();
  });

  it('carries the model chosen for this run, and leaves it absent by default', () => {
    const chosen = agentRequestSchema.parse({ taskKey: 'local:12', prompt: 'go', model: 'opus' });
    expect(chosen.model).toBe('opus');
    expect(agentRequestSchema.parse({ taskKey: 'local:12', prompt: 'go' }).model).toBeUndefined();
    expect(agentRequestSchema.safeParse({ taskKey: 'local:12', prompt: 'go', model: '  ' }).success).toBe(false);
  });

  it('carries an optional team id', () => {
    const team = agentRequestSchema.parse({ taskKey: 'local:12', prompt: 'go', team: 'core' });
    expect(team.team).toBe('core');
    expect(agentRequestSchema.parse({ taskKey: 'local:12', prompt: 'go' }).team).toBeUndefined();
    expect(agentRequestSchema.safeParse({ taskKey: 'local:12', prompt: 'go', team: ' ' }).success).toBe(false);
  });

  it('rejects an empty or blank task key', () => {
    for (const taskKey of ['', '   ']) {
      const result = agentRequestSchema.safeParse({ taskKey, prompt: 'go' });
      expect(result.success).toBe(false);
    }
  });

  it('rejects a brief that is not a JSON object', () => {
    const result = agentRequestSchema.safeParse({
      taskKey: 'local:12',
      prompt: 'go',
      brief: ['not', 'an', 'object'],
    });
    expect(result.success).toBe(false);
  });
});

describe('agent response contracts', () => {
  it('defaults empty patches and messages', () => {
    const response = agentResponseSchema.parse({ agent: 'fake', session: 's1' });
    expect(response.patches).toEqual([]);
    expect(response.messages).toEqual([]);
  });

  it('validates one hunk and an optional checkpoint request from CLI output', () => {
    const parsed = agentCliOutputSchema.parse({
      agent: 'opencode',
      session: 's1',
      patches: [patch],
    });
    expect(parsed.patches[0]?.files[0]?.hunks[0]?.oldStart).toBe(1);

    const output = agentCliOutputSchema.parse({
      agent: 'opencode',
      session: 's2',
      patches: [patch],
      checkpoint: true,
    });
    expect(output.checkpoint).toBe(true);
    expect(agentCliOutputSchema.parse({ agent: 'fake', session: 's3' }).checkpoint).toBe(false);
  });

  it('rejects a patch whose hunk starts at line zero', () => {
    const result = agentCliOutputSchema.safeParse({
      agent: 'opencode',
      session: 's3',
      patches: [{
        ...patch,
        files: [{ ...patch.files[0], hunks: [{ oldStart: 0, oldLines: [], newLines: [] }] }],
      }],
    });
    expect(result.success).toBe(false);
  });
});

describe('chat session contracts', () => {
  it('keeps persisted turns and their reviewable patches', () => {
    const session = chatSessionSchema.parse({
      id: 'chat-1', title: 'Fix parser', createdAt: '2026-01-01T00:00:00Z',
      updatedAt: '2026-01-01T00:01:00Z', taskKey: 'local:12', agent: 'fake', trust: 'task',
      turns: [{ prompt: 'Fix parser', agentSession: 'agent-1', messages: ['done'],
        patches: [patch], narrative: null, createdAt: '2026-01-01T00:01:00Z' }],
    });
    expect(session.turns[0]?.patches[0]?.id).toBe('p1');
  });
});

describe('plugin manifest contracts', () => {
  it('accepts the generic forge kind and its explicit read/write permissions', () => {
    const forge = {
      id: 'forge:github',
      label: 'GitHub',
      kind: 'forge' as const,
      version: '0.1.0',
      permissions: ['network:out', 'forge:read'] as const,
    };
    expect(pluginManifestSchema.parse(forge).kind).toBe('forge');
    expect(pluginManifestSchema.parse({ ...forge, permissions: ['forge:write'] }).permissions).toEqual([
      'forge:write',
    ]);
    expect(pluginManifestSchema.safeParse({ ...forge, permissions: ['forge:admin'] }).success).toBe(
      false,
    );
  });

  it('defaults capabilities and validates advertised plugin ids', () => {
    const manifest = agentPluginsSchema.parse([
      { id: 'fake', label: 'Fake', kind: 'agent', version: '0.1.0' },
    ]);
    expect(manifest[0]?.capabilities).toEqual([]);
    const narratives = narrativePluginsSchema.parse([
      { id: 'deterministic', label: 'Offline', kind: 'narrative', version: '0.1.0' },
    ]);
    expect(narratives[0]?.kind).toBe('narrative');
  });

  // Drift fixture: this is the wire shape emitted by fluid_core::PluginManifest.
  const processManifest = {
    id: 'opencode',
    label: 'opencode CLI',
    kind: 'agent' as const,
    version: '0.1.0',
    capabilities: ['run', 'patch', 'checkpoint-request'],
    config: { command: 'opencode', args: ['run', '--format', 'json'] },
    runtime: 'process' as const,
    host: 'server' as const,
    entry: 'opencode',
    permissions: ['process:spawn', 'network:out'] as const,
    slots: [],
    contractVersion: 1,
  };

  it('defaults delivery-tier fields for older built-in manifests', () => {
    const parsed = pluginManifestSchema.parse({
      id: 'fake',
      label: 'Fake agent (offline)',
      kind: 'agent',
      version: '0.1.0',
    });
    expect(parsed.runtime).toBe('native');
    expect(parsed.host).toBe('server');
    expect(parsed.entry).toBe('');
    expect(parsed.permissions).toEqual([]);
    expect(parsed.slots).toEqual([]);
    expect(parsed.contractVersion).toBe(1);
  });

  it('round-trips the full process manifest without changing port fields', () => {
    const json = JSON.parse(JSON.stringify(processManifest)) as unknown;
    expect(pluginManifestSchema.parse(json)).toEqual(processManifest);
  });

  it('rejects invalid runtime, host, permission and contract version values', () => {
    const invalid = [
      { runtime: 'electron' },
      { host: 'browser' },
      { permissions: ['files:all'] },
      { contractVersion: 0 },
      { contractVersion: 1.5 },
    ];
    for (const patch of invalid) {
      expect(
        pluginManifestSchema.safeParse({ ...processManifest, ...patch }).success,
      ).toBe(false);
    }
  });

  it('rejects blank identifiers, blank entries and duplicate lists', () => {
    for (const patch of [
      { id: ' ' },
      { label: ' ' },
      { version: ' ' },
      { entry: ' ' },
      { permissions: ['tasks:read', 'tasks:read'] },
      { slots: ['task.card.badge', 'task.card.badge'] },
      { slots: [''] },
    ]) {
      expect(
        pluginManifestSchema.safeParse({ ...processManifest, ...patch }).success,
      ).toBe(false);
    }
    expect(
      pluginManifestSchema.parse({ ...processManifest, entry: '' }).entry,
    ).toBe('');
  });
});

describe('narrative contracts', () => {
  it('defaults tone and maxWords', () => {
    const request = narrativeRequestSchema.parse({ facts: { risk: { level: 'medium' } } });
    expect(request.tone).toBe('');
    expect(request.maxWords).toBe(0);
  });

  it('rejects facts that are not an object', () => {
    expect(narrativeRequestSchema.safeParse({ facts: [] }).success).toBe(false);
  });

  it('defaults deterministic to false and requires text', () => {
    const response = narrativeResponseSchema.parse({
      text: 'Two files changed; risk is medium.',
      provider: 'cli',
      model: 'claude',
    });
    expect(response.deterministic).toBe(false);
    expect(narrativeResponseSchema.safeParse({ text: '', provider: 'cli', model: 'claude' }).success).toBe(false);
  });
});

describe('agentRunStopSchema', () => {
  it('reads whether a run was in flight for the conversation', () => {
    expect(agentRunStopSchema.parse({ stopped: true })).toEqual({ stopped: true });
    expect(agentRunStopSchema.parse({ stopped: false })).toEqual({ stopped: false });
    expect(() => agentRunStopSchema.parse({ stopped: 'yes' })).toThrow();
  });
});

describe('agent questions', () => {
  const question = {
    id: 'frm_1',
    items: [
      {
        key: 'q0',
        header: 'Color',
        question: 'Which color?',
        options: [{ value: 'red', label: 'red', description: 'You prefer red' }],
        multiple: false,
        custom: true,
      },
    ],
  };

  it('reads a question on the tool call that asked it', () => {
    const tool = toolActivitySchema.parse({ id: 'call_q', name: 'question', status: 'running', question });
    expect(tool.question?.items[0]?.options[0]?.label).toBe('red');
    expect(toolActivitySchema.parse({ id: 'call_r', name: 'read', status: 'done' }).question).toBeUndefined();
  });

  it('accepts one value or a list for each answered item', () => {
    const answer = { questionId: 'frm_1', answer: { q0: 'red', q1: ['a', 'b'] } };
    expect(questionAnswerSchema.parse(answer)).toEqual(answer);
    expect(() => questionAnswerSchema.parse({ questionId: '', answer: {} })).toThrow();
    expect(() => questionAnswerSchema.parse({ questionId: 'frm_1', answer: { q0: 3 } })).toThrow();
  });

  it('reads whether the run took the answer', () => {
    expect(answerQuestionResponseSchema.parse({ answered: true })).toEqual({ answered: true });
    expect(() => answerQuestionResponseSchema.parse({ answered: 'yes' })).toThrow();
  });
});

describe('chat turns keep their attachments', () => {
  it('defaults to no attachments for turns recorded before ADR-0049', () => {
    const turn = chatTurnSchema.parse({ prompt: 'hi', agentSession: 's', messages: [], patches: [], narrative: null, createdAt: '2026-11-27T10:00:00Z' });
    expect(turn.attachments).toEqual([]);
  });
});

describe('chat turns keep the context the agent reported', () => {
  const base = { prompt: 'hi', agentSession: 's', messages: [], patches: [], narrative: null, createdAt: '2026-11-27T10:00:00Z' };

  it('reads a reported context and leaves it absent when the agent reports none', () => {
    expect(chatTurnSchema.parse({ ...base, context: { used: 1200, size: 200000 } }).context).toEqual({ used: 1200, size: 200000 });
    expect(chatTurnSchema.parse(base).context).toBeUndefined();
  });

  it('refuses a negative or fractional context', () => {
    expect(() => contextUsageSchema.parse({ used: -1, size: 10 })).toThrow();
    expect(() => contextUsageSchema.parse({ used: 1.5, size: 10 })).toThrow();
  });
});
