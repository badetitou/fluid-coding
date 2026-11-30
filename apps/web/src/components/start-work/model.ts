import type { Team } from '@fluid-coding/contracts';

/** Value sent to `startTask` for "no team": one Fluid Agent run. */
export const SINGLE_AGENT = '';

/** Only teams with members can run; an empty team is skipped, as the server does. */
export function runnableTeams(teams: readonly Team[]): Team[] {
  return teams.filter((team) => team.members.length > 0);
}

/** First runnable team, or the single agent when there is none. */
export function defaultTeamChoice(teams: readonly Team[]): string {
  return runnableTeams(teams)[0]?.id ?? SINGLE_AGENT;
}

/** Keeps a selection that still exists; otherwise falls back to the default. */
export function settleChoice(choice: string | null, teams: readonly Team[]): string {
  if (choice === SINGLE_AGENT) return SINGLE_AGENT;
  if (choice && runnableTeams(teams).some((team) => team.id === choice)) return choice;
  return defaultTeamChoice(teams);
}

export function teamOptionLabel(team: Team): string {
  const count = team.members.length;
  return `${team.name} (${count} member${count === 1 ? '' : 's'})`;
}
