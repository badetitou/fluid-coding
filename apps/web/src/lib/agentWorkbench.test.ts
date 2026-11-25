import { describe, expect, it } from 'vitest';
import { agentRequestSchema, pluginManifestSchema } from '@fluid-coding/contracts';
import {
  agentWorkbenchReducer,
  errorMessage,
  initialAgentWorkbenchState,
  patchesFromResponse,
} from './agentWorkbench';
import { mockAgentResponse } from './mockCoding';

const response = mockAgentResponse(
  agentRequestSchema.parse({ taskKey: 'local:12', prompt: 'fix the parser' }),
);

describe('agentWorkbenchReducer', () => {
  it('stores an agent run and tracks applied patches', () => {
    const running = agentWorkbenchReducer(initialAgentWorkbenchState, {
      type: 'run',
      value: response,
    });
    expect(running.response?.agent).toBe('fake');
    expect(running.applied).toEqual([]);

    const patch = patchesFromResponse(running.response)[0];
    if (!patch) throw new Error('test response must include a patch');
    const applied = agentWorkbenchReducer(running, { type: 'applied', value: patch.id });
    expect(applied.applied).toEqual([patch.id]);
    expect(
      agentWorkbenchReducer(applied, { type: 'applied', value: patch.id }).applied,
    ).toHaveLength(1);
  });

  it('clears narrative when a new run arrives', () => {
    const withNarrative = agentWorkbenchReducer(initialAgentWorkbenchState, {
      type: 'narrative',
      value: { text: 'extra', provider: 'deterministic', model: 'local', deterministic: true },
    });
    const rerun = agentWorkbenchReducer(withNarrative, { type: 'run', value: response });
    expect(rerun.narrative).toBeNull();
  });

  it('normalizes errors', () => {
    expect(errorMessage(new Error('boom'))).toBe('boom');
    expect(errorMessage('plain')).toBe('plain');
  });

  it('reopens a persisted conversation at its latest turn', () => {
    const loaded = agentWorkbenchReducer(initialAgentWorkbenchState, { type: 'loadSession', value: {
      id: 'chat-1', title: 'Parser', createdAt: '2026-01-01', updatedAt: '2026-01-02',
      taskKey: 'local:12', agent: 'fake', trust: 'propose', turns: [{ prompt: 'Follow up',
        agentSession: 'agent-2', messages: ['done'], patches: response.patches,
        narrative: null, createdAt: '2026-01-02' }],
    } });
    expect(loaded.activeConversationId).toBe('chat-1');
    expect(loaded.submittedPrompt).toBe('Follow up');
    expect(loaded.response?.session).toBe('agent-2');
  });

  it('starts a clean conversation without losing loaded plugins or checkpoints', () => {
    const configured = {
      ...initialAgentWorkbenchState,
      plugins: [pluginManifestSchema.parse({ id: 'fake', label: 'Fake', kind: 'agent', version: '0.1.0' })],
      checkpoints: [{ id: 'cp-1', label: 'before edit', createdAt: '2026-01-01', files: ['a.ts'], fileRepos: {} }],
      submittedPrompt: 'old request',
    };
    const reset = agentWorkbenchReducer(configured, { type: 'reset' });
    expect(reset.submittedPrompt).toBeNull();
    expect(reset.plugins).toEqual(configured.plugins);
    expect(reset.checkpoints).toEqual(configured.checkpoints);
  });
});
