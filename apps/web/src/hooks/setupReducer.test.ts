import { setupGuidedInputSchema } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { mockSetupProposal } from '../lib/setupMock';
import { initialState, setupReducer } from './setupReducer';

describe('setupReducer', () => {
  it('marks the guided form dirty on edit and clears the error', () => {
    const next = setupReducer({ ...initialState, error: 'x' }, { type: 'guided', value: { name: 'a' } });
    expect(next.guided.name).toBe('a');
    expect(next.guidedDirty).toBe(true);
    expect(next.error).toBeNull();
  });

  it('adds and removes permissions without duplicates', () => {
    const add = { type: 'permission', permission: 'workspace:write', allowed: true } as const;
    const once = setupReducer(initialState, add);
    const twice = setupReducer(once, add);
    expect(twice.allowedPermissions).toEqual(['workspace:write']);
    const removed = setupReducer(twice, { ...add, allowed: false });
    expect(removed.allowedPermissions).toEqual([]);
  });

  it('resets applied result and permissions on a new proposal', () => {
    const state = { ...initialState, allowedPermissions: ['network:out'] };
    const proposal = mockSetupProposal({ mode: 'guided', guided: setupGuidedInputSchema.parse({ name: 'a', root: '/a' }) });
    const next = setupReducer(state, { type: 'proposal', value: proposal });
    expect(next.allowedPermissions).toEqual([]);
    expect(next.applied).toBeNull();
  });
});
