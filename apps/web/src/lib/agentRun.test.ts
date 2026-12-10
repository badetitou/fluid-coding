import { describe, expect, it } from 'vitest';
import { mockGeneralView } from './settingsMock';
import { newConversationId, runPreflightError } from './agentRun';

describe('runPreflightError', () => {
  it('rejects a blank prompt', () => {
    expect(runPreflightError('  ', null)).toMatch(/Describe/);
  });
  it('rejects a send when settings are loaded but no default agent is chosen', () => {
    const settings = { ...mockGeneralView(), selected: null, defaultAgent: null };
    expect(runPreflightError('go', settings)).toMatch(/Choose an agent/);
  });
  it('accepts a prompt while settings are still loading', () => {
    expect(runPreflightError('go', null)).toBeNull();
  });
});

describe('newConversationId', () => {
  it('is deterministic for given inputs and prefixed', () => {
    expect(newConversationId(36, 0.5)).toBe(newConversationId(36, 0.5));
    expect(newConversationId(36, 0.5).startsWith('chat-10-')).toBe(true);
  });
});
