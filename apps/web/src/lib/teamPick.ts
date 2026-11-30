import type { Team, TeamMember } from '@fluid-coding/contracts';
import { leadOf } from '../teams/lead';

/** Pure helpers for the dock's team picker (ADR-0054). The stored choice lives in `teamChoiceStore.ts`. */

export type TeamResolution =
  | { kind: 'none' }
  | { kind: 'team'; team: Team }
  /** The stored id names no team any more: the run falls back to no team, and the UI says so. */
  | { kind: 'vanished'; id: string };

export function resolveTeamChoice(choice: string | null, teams: readonly Team[]): TeamResolution {
  if (!choice) return { kind: 'none' };
  const team = teams.find((item) => item.id === choice);
  return team ? { kind: 'team', team } : { kind: 'vanished', id: choice };
}

/** "Lead: reviewer (claude)"; an empty team has no lead to name. */
export function leadLabel(team: Team): string {
  const lead: TeamMember | undefined = leadOf(team);
  return lead ? `Lead: ${lead.role} (${lead.providerId})` : 'Lead: none (add a member on the Teams page)';
}

export function vanishedNotice(id: string): string {
  return `Team "${id}" no longer exists. Runs use no team.`;
}

