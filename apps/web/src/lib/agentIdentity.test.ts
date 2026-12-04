import { describe, expect, it } from 'vitest';
import { mockGeneralView } from './settingsMock';
import { agentIdentity, displayAgent } from './agentIdentity';

describe('agentIdentity', () => {
  it('waits for settings instead of inventing an agent', () => {
    expect(agentIdentity(null)).toEqual({
      id: null,
      agentId: null,
      label: 'Loading agent…',
      command: '',
      configured: false,
    });
  });

  it('reports an unset default honestly', () => {
    const view = { ...mockGeneralView(), selected: null, defaultAgent: null };
    expect(agentIdentity(view)).toEqual({
      id: null,
      agentId: null,
      label: 'No agent selected',
      command: '',
      configured: false,
    });
  });

  it('shows the default agent provider label and its effective command', () => {
    const identity = agentIdentity(mockGeneralView());
    expect(identity.configured).toBe(true);
    expect(identity.agentId).toBe('claude-code');
    expect(identity.label).toBe('Claude');
    expect(identity.command).toBe(mockGeneralView().effectiveCommand);
  });

  it('names an installed default agent by its registry label', () => {
    const view = {
      ...mockGeneralView(),
      selected: null,
      defaultAgent: 'extra-agent',
      agents: [{ id: 'extra-agent', label: 'Extra agent', provider: null }],
    };
    expect(agentIdentity(view).label).toBe('Extra agent');
  });

  it('maps the default agent id to its label but keeps real session agents', () => {
    const identity = agentIdentity(mockGeneralView());
    expect(displayAgent('claude-code', identity)).toBe('Claude');
    expect(displayAgent(undefined, identity)).toBe('Claude');
    expect(displayAgent('claude', identity)).toBe('Claude');
    expect(displayAgent('opencode', identity)).toBe('opencode');
  });
});
