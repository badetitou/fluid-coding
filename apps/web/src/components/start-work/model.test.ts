import { describe, expect, it } from 'vitest';
import type { Team } from '@fluid-coding/contracts';
import { defaultTeamChoice, runnableTeams, settleChoice, teamOptionLabel } from './model';

const member = { id: 'm1', role: 'Coder', providerId: 'claude-code', model: '', instructions: '' };
const empty: Team = { id: 'empty', name: 'Empty', members: [] };
const core: Team = { id: 'core', name: 'Core', members: [member] };
const duo: Team = { id: 'duo', name: 'Duo', members: [member, { ...member, id: 'm2' }] };

describe('start work team choice', () => {
  it('skips teams without members', () => {
    expect(runnableTeams([empty, core])).toEqual([core]);
  });

  it('defaults to the first runnable team or the single agent', () => {
    expect(defaultTeamChoice([empty, core, duo])).toBe('core');
    expect(defaultTeamChoice([empty])).toBe('');
    expect(defaultTeamChoice([])).toBe('');
  });

  it('keeps a valid choice and repairs a stale one', () => {
    expect(settleChoice('duo', [core, duo])).toBe('duo');
    expect(settleChoice('', [core, duo])).toBe('');
    expect(settleChoice('gone', [core, duo])).toBe('core');
    expect(settleChoice(null, [core])).toBe('core');
  });

  it('labels the member count', () => {
    expect(teamOptionLabel(core)).toBe('Core (1 member)');
    expect(teamOptionLabel(duo)).toBe('Duo (2 members)');
  });
});
