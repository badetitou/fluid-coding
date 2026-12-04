import { describe, expect, it } from 'vitest';
import { mockGeneralView } from './settingsMock';
import { newConversationId, runPreflightError, withAppliedCheckpoint } from './agentRun';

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

describe('withAppliedCheckpoint', () => {
  it('prepends a new checkpoint and does not duplicate', () => {
    const once = withAppliedCheckpoint([], 'p1', 'cp1', [], '2026-01-01T00:00:00Z');
    expect(once?.map((c) => c.id)).toEqual(['cp1']);
    expect(withAppliedCheckpoint(once ?? [], 'p1', 'cp1', [], '2026-01-01T00:00:00Z')).toBeNull();
    expect(once?.[0]?.label).toBe('before p1');
  });
});
