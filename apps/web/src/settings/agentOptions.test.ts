import { describe, expect, it } from 'vitest';
import { mockGeneralView } from '../lib/settingsMock';
import { agentOptions } from './agentOptions';

describe('agentOptions', () => {
  const { agents } = mockGeneralView();

  it('lists the registry agents and keeps the saved default selectable', () => {
    expect(agentOptions(agents, 'claude-code').map((option) => option.id)).toEqual([
      'opencode',
      'claude-code',
      'codex',
    ]);
  });

  it('asks for a choice while there is no default', () => {
    expect(agentOptions(agents, null)[0]).toEqual({ id: '', label: 'Choose an agent' });
  });

  it('names a default the registry no longer lists instead of hiding it', () => {
    expect(agentOptions(agents, 'gone')[0]).toEqual({ id: 'gone', label: 'gone (not available)' });
  });
});
