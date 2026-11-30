import type { Team, TeamMember } from '@fluid-coding/contracts';

export { leadOf } from './lead';

/** Pure helpers for the teams panel: id generation, edits and validation. React only renders. */

export interface ProviderChoice {
  id: string;
  label: string;
}

export interface MemberDraft {
  role: string;
  providerId: string;
  model: string;
  instructions: string;
}

export const emptyMemberDraft = (providerId = ''): MemberDraft => ({
  role: '',
  providerId,
  model: '',
  instructions: '',
});

export function slug(text: string): string {
  const base = text
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
  return base || 'item';
}

/** Returns the slug of `text`, or `slug-2`, `slug-3`… when the id is already taken. */
export function uniqueId(text: string, taken: readonly string[]): string {
  const base = slug(text);
  if (!taken.includes(base)) return base;
  let n = 2;
  while (taken.includes(`${base}-${n}`)) n += 1;
  return `${base}-${n}`;
}

export function addTeam(teams: Team[], name: string): Team[] {
  const id = uniqueId(
    name,
    teams.map((team) => team.id),
  );
  return [...teams, { id, name: name.trim(), members: [] }];
}

export function renameTeam(teams: Team[], id: string, name: string): Team[] {
  return teams.map((team) => (team.id === id ? { ...team, name: name.trim() } : team));
}

export function removeTeam(teams: Team[], id: string): Team[] {
  return teams.filter((team) => team.id !== id);
}

export function memberFromDraft(draft: MemberDraft, id: string): TeamMember {
  const member: TeamMember = {
    id,
    role: draft.role.trim(),
    providerId: draft.providerId,
  };
  if (draft.model.trim()) member.model = draft.model.trim();
  if (draft.instructions.trim()) member.instructions = draft.instructions.trim();
  return member;
}

export function draftFromMember(member: TeamMember): MemberDraft {
  return {
    role: member.role,
    providerId: member.providerId,
    model: member.model ?? '',
    instructions: member.instructions ?? '',
  };
}

export function addMember(teams: Team[], teamId: string, draft: MemberDraft): Team[] {
  return teams.map((team) => {
    if (team.id !== teamId) return team;
    const id = uniqueId(
      draft.role,
      team.members.map((member) => member.id),
    );
    return { ...team, members: [...team.members, memberFromDraft(draft, id)] };
  });
}

export function updateMember(
  teams: Team[],
  teamId: string,
  memberId: string,
  draft: MemberDraft,
): Team[] {
  return teams.map((team) =>
    team.id === teamId
      ? {
          ...team,
          members: team.members.map((m) => (m.id === memberId ? memberFromDraft(draft, m.id) : m)),
        }
      : team,
  );
}

export function removeMember(teams: Team[], teamId: string, memberId: string): Team[] {
  return teams.map((team) => {
    if (team.id !== teamId) return team;
    const { lead, ...rest } = team;
    const members = team.members.filter((member) => member.id !== memberId);
    // A lead naming no member is rejected on save: removing the lead hands the role to the first member.
    return lead === memberId ? { ...rest, members } : { ...team, members };
  });
}

/** Names `memberId` as lead. The first member is the default, so choosing it stores no `lead`. */
export function setLead(teams: Team[], teamId: string, memberId: string): Team[] {
  return teams.map((team) => {
    if (team.id !== teamId || !team.members.some((member) => member.id === memberId)) return team;
    const { lead: _previous, ...rest } = team;
    return team.members[0]?.id === memberId ? rest : { ...rest, lead: memberId };
  });
}

/** First problem with a member draft, or null when it can be saved. */
export function validateMember(
  draft: MemberDraft,
  providers: readonly ProviderChoice[],
): string | null {
  if (!draft.role.trim()) return 'Give the member a role.';
  if (!draft.providerId) return 'Choose a provider.';
  if (!providers.some((provider) => provider.id === draft.providerId)) {
    return `Provider "${draft.providerId}" is not in the agent registry.`;
  }
  return null;
}

/** Team-level problems keyed by team id (blank name, unknown provider). */
export function validateTeams(
  teams: readonly Team[],
  providers: readonly ProviderChoice[],
): Record<string, string> {
  const problems: Record<string, string> = {};
  for (const team of teams) {
    if (!team.name.trim()) {
      problems[team.id] = 'Name the team.';
      continue;
    }
    const bad = team.members.find((member) => !providers.some((p) => p.id === member.providerId));
    if (bad) problems[team.id] = `${bad.role} uses unknown provider "${bad.providerId}".`;
  }
  return problems;
}

/**
 * Draft to show once a save resolves: the server's copy, unless the user edited the draft after
 * the save started (`current` differs from `sent`), in which case the newer edits stay.
 */
export function settleDraft(
  current: readonly Team[],
  sent: readonly Team[],
  returned: Team[],
): Team[] {
  return isDirty(sent, current) ? (current as Team[]) : returned;
}

/** Position-qualified team label ("2: Core") so two teams with one name stay distinguishable. */
export function teamTag(teams: readonly Team[], id: string): string {
  const index = teams.findIndex((team) => team.id === id);
  const name = teams[index]?.name.trim() || 'unnamed team';
  return `${index + 1}: ${name}`;
}

export function isDirty(saved: readonly Team[], draft: readonly Team[]): boolean {
  return JSON.stringify(saved) !== JSON.stringify(draft);
}

/** Chip text: role, provider and optional model. */
export function memberSummary(member: TeamMember): string {
  return [member.role, member.providerId, member.model].filter(Boolean).join(' · ');
}

export function memberCountLabel(count: number): string {
  return count === 1 ? '1 member' : `${count} members`;
}
