import { describe, expect, it } from 'vitest';
import type { Team } from '@fluid-coding/contracts';
import { buildRequest, diffTeams, hasChanges, memberDiffText } from './assistantModel';

const dev = { id: 'dev', role: 'Developer', providerId: 'claude' };
const rev = { id: 'rev', role: 'Reviewer', providerId: 'codex' };
const core: Team = { id: 'core', name: 'Core', members: [dev, rev] };

describe('buildRequest', () => {
  it('appends the trimmed goal to the transcript and carries current teams', () => {
    const req = buildRequest([{ role: 'assistant', content: 'hi' }], '  build a team ', [core]);
    expect(req.messages).toEqual([
      { role: 'assistant', content: 'hi' },
      { role: 'user', content: 'build a team' },
    ]);
    expect(req.teams.teams).toEqual([core]);
  });
});

describe('diffTeams', () => {
  it('reports nothing for identical documents', () => {
    expect(hasChanges(diffTeams([core], [core]))).toBe(false);
  });

  it('marks added, changed and removed members', () => {
    const qa = { id: 'qa', role: 'QA', providerId: 'claude' };
    const next: Team = { ...core, members: [{ ...dev, model: 'opus' }, qa] };
    const [team] = diffTeams([core], [next]);
    expect(team?.kind).toBe('changed');
    expect(team?.members.map((m) => m.kind)).toEqual(['changed', 'added', 'removed']);
    expect(memberDiffText(team!.members[0]!)).toContain('model changed');
  });

  it('marks added and removed teams', () => {
    const fresh: Team = { id: 'ops', name: 'Ops', members: [dev] };
    const diff = diffTeams([core], [fresh]);
    expect(diff.map((t) => [t.id, t.kind])).toEqual([
      ['ops', 'added'],
      ['core', 'removed'],
    ]);
    expect(diff[1]?.members.every((m) => m.kind === 'removed')).toBe(true);
  });

  it('flags a rename as a change', () => {
    expect(diffTeams([core], [{ ...core, name: 'Platform' }])[0]?.kind).toBe('changed');
  });
});
