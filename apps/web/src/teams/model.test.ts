import { describe, expect, it } from 'vitest';
import type { Team, TeamMember } from '@fluid-coding/contracts';
import {
  addMember,
  addTeam,
  emptyMemberDraft,
  isDirty,
  leadOf,
  setLead,
  memberSummary,
  removeMember,
  removeTeam,
  renameTeam,
  settleDraft,
  teamTag,
  uniqueId,
  updateMember,
  validateMember,
  validateTeams,
} from './model';

const providers = [{ id: 'claude-code', label: 'Claude Code' }];
const draft = {
  role: 'Reviewer',
  providerId: 'claude-code',
  model: ' opus ',
  instructions: '',
};

describe('teams model', () => {
  it('makes ids unique', () => {
    expect(uniqueId('Core Team!', [])).toBe('core-team');
    expect(uniqueId('core', ['core', 'core-2'])).toBe('core-3');
    expect(uniqueId('###', [])).toBe('item');
  });

  it('adds, renames and removes teams without mutating', () => {
    const base: Team[] = [];
    const one = addTeam(base, ' Core ');
    expect(one).toEqual([{ id: 'core', name: 'Core', members: [] }]);
    expect(addTeam(one, 'core')[1]?.id).toBe('core-2');
    expect(renameTeam(one, 'core', 'Platform')[0]?.name).toBe('Platform');
    expect(removeTeam(one, 'core')).toEqual([]);
    expect(base).toEqual([]);
  });

  it('adds, updates and removes members, dropping blank optionals', () => {
    let teams = addTeam([], 'Core');
    teams = addMember(teams, 'core', draft);
    teams = addMember(teams, 'core', draft);
    const members = teams[0]?.members ?? [];
    expect(members.map((m) => m.id)).toEqual(['reviewer', 'reviewer-2']);
    expect(members[0]).toEqual({
      id: 'reviewer',
      role: 'Reviewer',
      providerId: 'claude-code',
      model: 'opus',
    });
    teams = updateMember(teams, 'core', 'reviewer', {
      ...draft,
      model: '',
      instructions: 'Be terse',
    });
    expect(teams[0]?.members[0]).toEqual({
      id: 'reviewer',
      role: 'Reviewer',
      providerId: 'claude-code',
      instructions: 'Be terse',
    });
    teams = removeMember(teams, 'core', 'reviewer');
    expect(teams[0]?.members.map((m) => m.id)).toEqual(['reviewer-2']);
  });

  it('validates member drafts against the registry', () => {
    expect(validateMember(emptyMemberDraft('claude-code'), providers)).toMatch(/role/);
    expect(validateMember({ ...draft, providerId: '' }, providers)).toMatch(/provider/i);
    expect(validateMember({ ...draft, providerId: 'x' }, providers)).toMatch(/registry/);
    expect(validateMember(draft, providers)).toBeNull();
  });

  it('reports team problems and dirtiness', () => {
    const teams = addMember(addTeam([], 'Core'), 'core', {
      ...draft,
      providerId: 'gone',
    });
    expect(validateTeams(teams, providers)['core']).toMatch(/unknown provider/);
    expect(validateTeams(renameTeam(teams, 'core', ' '), providers)['core']).toMatch(/Name/);
    expect(isDirty(teams, teams)).toBe(false);
    expect(isDirty(teams, removeTeam(teams, 'core'))).toBe(true);
  });

  it('trims renamed teams and still rejects a blank name', () => {
    const one = addTeam([], 'Core');
    expect(renameTeam(one, 'core', '  Platform ')[0]?.name).toBe('Platform');
    expect(validateTeams(renameTeam(one, 'core', '   '), providers)['core']).toMatch(/Name/);
  });

  it('keeps edits made during a save dirty', () => {
    const sent = addTeam([], 'Core');
    const returned = sent.map((team) => ({ ...team }));
    const edited = renameTeam(sent, 'core', 'Platform');
    expect(settleDraft(sent, sent, returned)).toBe(returned);
    const next = settleDraft(edited, sent, returned);
    expect(next).toBe(edited);
    expect(isDirty(returned, next)).toBe(true);
  });

  it('qualifies team labels with their position', () => {
    const teams = addTeam(addTeam([], 'Core'), 'Core');
    expect(teamTag(teams, 'core-2')).toBe('2: Core');
    expect(teamTag(renameTeam(teams, 'core', ' '), 'core')).toBe('1: unnamed team');
  });

  it('summarises a member', () => {
    expect(memberSummary({ id: 'a', role: 'Dev', providerId: 'x' })).toBe('Dev · x');
    expect(memberSummary({ id: 'a', role: 'Dev', providerId: 'x', model: 'm' })).toBe(
      'Dev · x · m',
    );
  });
});

describe('team lead', () => {
  const member = (id: string): TeamMember => ({ id, role: id, providerId: 'claude' });
  const team = (lead?: string): Team => ({
    id: 'core',
    name: 'Core',
    members: [member('a'), member('b'), member('c')],
    ...(lead ? { lead } : {}),
  });

  it('defaults to the first member and honours a named lead', () => {
    expect(leadOf(team())?.id).toBe('a');
    expect(leadOf(team('c'))?.id).toBe('c');
    expect(leadOf({ id: 'x', name: 'X', members: [] })).toBeUndefined();
  });

  it('stores no lead when the first member is chosen', () => {
    expect(setLead([team('c')], 'core', 'a')[0]).not.toHaveProperty('lead');
    expect(setLead([team()], 'core', 'b')[0]?.lead).toBe('b');
  });

  it('ignores a member who is not on the team', () => {
    expect(setLead([team()], 'core', 'zzz')[0]).toEqual(team());
  });

  it('drops the lead when the lead is removed, and keeps it otherwise', () => {
    expect(removeMember([team('b')], 'core', 'b')[0]).not.toHaveProperty('lead');
    expect(removeMember([team('b')], 'core', 'c')[0]?.lead).toBe('b');
  });
});
