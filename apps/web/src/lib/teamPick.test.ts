import { describe, expect, it, vi } from 'vitest';
import type { Team } from '@fluid-coding/contracts';
import { readTeamChoice, teamChoiceKey, teamQuery, writeTeamChoice, type TeamStorage } from './teamChoiceStore';
import { leadLabel, resolveTeamChoice, vanishedNotice } from './teamPick';

const team: Team = {
  id: 'core',
  name: 'Core',
  lead: 'rev',
  members: [
    { id: 'dev', role: 'implementer', providerId: 'opencode' },
    { id: 'rev', role: 'reviewer', providerId: 'claude' },
  ],
};

function memory(): TeamStorage & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return {
    data,
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => void data.set(key, value),
    removeItem: (key) => void data.delete(key),
  };
}

describe('team choice storage', () => {
  it('is kept per project', () => {
    const storage = memory();
    writeTeamChoice(storage, 'a', 'core');
    expect(readTeamChoice(storage, 'a')).toBe('core');
    expect(readTeamChoice(storage, 'b')).toBeNull();
    expect(teamChoiceKey('a')).not.toBe(teamChoiceKey('b'));
  });

  it('clears on null and ignores a project-less workspace', () => {
    const storage = memory();
    writeTeamChoice(storage, 'a', 'core');
    writeTeamChoice(storage, 'a', null);
    expect(readTeamChoice(storage, 'a')).toBeNull();
    writeTeamChoice(storage, null, 'core');
    expect(storage.data.size).toBe(0);
    expect(readTeamChoice(storage, null)).toBeNull();
  });

  it('survives a storage that throws', () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    const broken: TeamStorage = {
      getItem: () => { throw new Error('blocked'); },
      setItem: () => { throw new Error('blocked'); },
      removeItem: () => { throw new Error('blocked'); },
    };
    expect(readTeamChoice(broken, 'a')).toBeNull();
    expect(() => writeTeamChoice(broken, 'a', 'core')).not.toThrow();
    warn.mockRestore();
  });
});

describe('resolveTeamChoice', () => {
  it('finds the team, or reports it vanished', () => {
    expect(resolveTeamChoice(null, [team])).toEqual({ kind: 'none' });
    expect(resolveTeamChoice('core', [team])).toEqual({ kind: 'team', team });
    expect(resolveTeamChoice('gone', [team])).toEqual({ kind: 'vanished', id: 'gone' });
    expect(vanishedNotice('gone')).toContain('"gone"');
  });
});

describe('leadLabel', () => {
  it('names the lead role and provider', () => {
    expect(leadLabel(team)).toBe('Lead: reviewer (claude)');
    expect(leadLabel({ ...team, lead: undefined })).toBe('Lead: implementer (opencode)');
    expect(leadLabel({ ...team, members: [] })).toContain('none');
  });
});

describe('teamQuery', () => {
  it('drops blank values', () => {
    expect(teamQuery(null)).toBeUndefined();
    expect(teamQuery('  ')).toBeUndefined();
    expect(teamQuery('core')).toBe('core');
  });
});
