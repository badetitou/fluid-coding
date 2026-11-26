import { describe, expect, it } from 'vitest';
import { mockGeneralView } from './settingsMock';
import { agentIdentity, displayAgent } from './agentIdentity';

describe('agentIdentity', () => {
  it('waits for settings instead of inventing a provider', () => {
    expect(agentIdentity(null)).toEqual({
      id: null,
      label: 'Loading provider…',
      command: '',
      configured: false,
    });
  });

  it('reports an unset selection honestly', () => {
    const view = { ...mockGeneralView(), selected: null };
    expect(agentIdentity(view)).toEqual({
      id: null,
      label: 'No provider selected',
      command: '',
      configured: false,
    });
  });

  it('shows the selected provider label and its effective command', () => {
    const identity = agentIdentity(mockGeneralView());
    expect(identity.configured).toBe(true);
    expect(identity.label).toBe('Claude');
    expect(identity.command).toBe(mockGeneralView().effectiveCommand);
  });

  it('maps the virtual id to the current provider but keeps real session agents', () => {
    const identity = agentIdentity(mockGeneralView());
    expect(displayAgent('fluid', identity)).toBe('Claude');
    expect(displayAgent(undefined, identity)).toBe('Claude');
    expect(displayAgent('claude', identity)).toBe('Claude');
    expect(displayAgent('opencode', identity)).toBe('opencode');
  });
});
