import { describe, expect, it } from 'vitest';
import {
  agentCliOutputSchema,
  agentPluginsSchema,
  agentRequestSchema,
  agentResponseSchema,
  narrativePluginsSchema,
  narrativeRequestSchema,
  narrativeResponseSchema,
  patchProposalSchema,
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

describe('agentRequestSchema', () => {
  it('defaults to propose mode with no files or brief', () => {
    const request = agentRequestSchema.parse({ taskKey: 'local:12', prompt: 'Fix the parser' });
    expect(request.trust).toBe('propose');
    expect(request.files).toEqual([]);
    expect(request.brief).toBeUndefined();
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
    const parsed = patchProposalSchema.parse(patch);
    expect(parsed.files[0]?.hunks[0]?.oldStart).toBe(1);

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
    const result = patchProposalSchema.safeParse({
      ...patch,
      files: [{ ...patch.files[0], hunks: [{ oldStart: 0, oldLines: [], newLines: [] }] }],
    });
    expect(result.success).toBe(false);
  });
});

describe('plugin manifest contracts', () => {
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
