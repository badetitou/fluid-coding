import type { Team, TeamMember } from '@fluid-coding/contracts';

/** The member who leads a team run: the named lead, or the first member when none is named. */
export function leadOf(team: Team): TeamMember | undefined {
  return team.members.find((member) => member.id === team.lead) ?? team.members[0];
}
