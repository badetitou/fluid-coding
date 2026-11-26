import { describe, expect, it } from 'vitest';
import type { Team } from '@fluid-coding/contracts';
import {
  addMember,
  addTeam,
  emptyMemberDraft,
  isDirty,
  memberSummary,
  removeMember,
  removeTeam,
  renameTeam,
  uniqueId,
  updateMember,
  validateMember,
  validateTeams,
} from './model';

const providers = [{ id: 'claude-code', label: 'Claude Code' }];
const draft = { role: 'Reviewer', providerId: 'claude-code', model: ' opus ', instructions: '' };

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
    const teams = addMember(addTeam([], 'Core'), 'core', { ...draft, providerId: 'gone' });
    expect(validateTeams(teams, providers)['core']).toMatch(/unknown provider/);
    expect(validateTeams(renameTeam(teams, 'core', ' '), providers)['core']).toMatch(/Name/);
    expect(isDirty(teams, teams)).toBe(false);
    expect(isDirty(teams, removeTeam(teams, 'core'))).toBe(true);
  });

  it('summarises a member', () => {
    expect(memberSummary({ id: 'a', role: 'Dev', providerId: 'x' })).toBe('Dev · x');
    expect(memberSummary({ id: 'a', role: 'Dev', providerId: 'x', model: 'm' })).toBe(
      'Dev · x · m',
    );
  });
});
