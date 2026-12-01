import { describe, expect, it } from 'vitest';
import { mockGeneralView } from '../../lib/settingsMock';
import { agentLabel, focusAfterClose, INTENTS, intentHint } from './intakeModel';

describe('intents', () => {
  it('offers Ask and Create a task, in that order', () => {
    expect(INTENTS.map((intent) => intent.label)).toEqual(['Ask', 'Create a task']);
  });

  it('says what Send does for each intent', () => {
    expect(intentHint('create', 'fluid')).toContain('Nothing is created until you confirm');
    expect(intentHint('ask', 'fluid')).toContain('answers questions');
  });
});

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
