import type {
  AssistantMessage,
  Team,
  TeamMember,
  TeamsAssistantRequest,
} from '@fluid-coding/contracts';
import { memberSummary } from './model';

/** Pure logic for the Teams assistant: request building and the proposal preview diff. */

export function buildRequest(
  transcript: readonly AssistantMessage[],
  goal: string,
  teams: readonly Team[],
): TeamsAssistantRequest {
  return {
    messages: [...transcript, { role: 'user', content: goal.trim() }],
    teams: { teams: [...teams] },
  };
}

export type DiffKind = 'added' | 'changed' | 'removed' | 'same';

export interface MemberDiff {
  kind: DiffKind;
  member: TeamMember;
  before?: TeamMember;
}

export interface TeamDiff {
  kind: DiffKind;
  id: string;
  name: string;
  members: MemberDiff[];
}

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

function diffMembers(
  current: readonly TeamMember[],
  proposed: readonly TeamMember[],
): MemberDiff[] {
  const out: MemberDiff[] = proposed.map((member) => {
    const before = current.find((item) => item.id === member.id);
    if (!before) return { kind: 'added', member };
    return { kind: same(before, member) ? 'same' : 'changed', member, before };
  });
  for (const member of current) {
    if (!proposed.some((item) => item.id === member.id)) out.push({ kind: 'removed', member });
  }
  return out;
}

/** Matches teams by id: proposed order first, then removed teams. */
export function diffTeams(current: readonly Team[], proposed: readonly Team[]): TeamDiff[] {
  const out: TeamDiff[] = proposed.map((team) => {
    const before = current.find((item) => item.id === team.id);
    const members = diffMembers(before?.members ?? [], team.members);
    const changed = before?.name !== team.name || members.some((m) => m.kind !== 'same');
    return {
      kind: !before ? 'added' : changed ? 'changed' : 'same',
      id: team.id,
      name: team.name,
      members,
    };
  });
  for (const team of current) {
    if (proposed.some((item) => item.id === team.id)) continue;
    out.push({
      kind: 'removed',
      id: team.id,
      name: team.name,
      members: team.members.map((member) => ({ kind: 'removed', member })),
    });
  }
  return out;
}

export const hasChanges = (diff: readonly TeamDiff[]) => diff.some((team) => team.kind !== 'same');

export function diffLabel(kind: DiffKind): string {
  return { added: 'Added', changed: 'Changed', removed: 'Removed', same: 'Unchanged' }[kind];
}

/** One-line description of a member diff, naming what changed for `changed` rows. */
export function memberDiffText(diff: MemberDiff): string {
  const base = memberSummary(diff.member);
  if (diff.kind !== 'changed' || !diff.before) return base;
  const fields = (['role', 'providerId', 'model', 'instructions'] as const)
    .filter((key) => diff.before?.[key] !== diff.member[key])
    .map((key) => (key === 'providerId' ? 'provider' : key));
  return `${base} (${fields.join(', ')} changed)`;
}
