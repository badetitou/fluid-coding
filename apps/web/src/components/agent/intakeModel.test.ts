import { describe, expect, it } from 'vitest';
import { mockGeneralView } from '../../lib/settingsMock';
import { agentLabel, focusAfterClose } from './intakeModel';

describe('agentLabel', () => {
  it('names the provider, and falls back to the agent name alone', () => {
    const view = mockGeneralView();
    const selected = view.providers.find((item) => item.id === view.selected);
    expect(agentLabel(view)).toBe(selected ? `Fluid Agent · ${selected.label}` : 'Fluid Agent');
    expect(agentLabel(null)).toBe('Fluid Agent');
    expect(agentLabel({ ...view, selected: null })).toBe('Fluid Agent');
  });
});

describe('focusAfterClose', () => {
  const opener = { isConnected: true, name: 'opener' };
  const toggle = { isConnected: true, name: 'toggle' };

  it('returns to the opener, else the toggle, and only when focus was lost', () => {
    expect(focusAfterClose(true, opener, toggle)).toBe(opener);
    expect(focusAfterClose(true, { ...opener, isConnected: false }, toggle)).toBe(toggle);
    expect(focusAfterClose(true, null, toggle)).toBe(toggle);
    expect(focusAfterClose(false, opener, toggle)).toBeNull();
  });
});
