import { describe, expect, it } from 'vitest';
import { agentRequestSchema } from '@fluid-coding/contracts';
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
});
