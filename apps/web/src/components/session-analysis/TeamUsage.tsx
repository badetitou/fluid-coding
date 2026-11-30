import type { TeamUsage as TeamUsageData } from '@fluid-coding/contracts';
import { Pill } from '../Pill';
import { memberStatus, memberTone } from './model';

/** Compact strip: the team a run used and what each member did, as far as the trace shows. */
export function TeamUsage({ team }: { team: TeamUsageData }) {
  return (
    <section className="team-usage" aria-label={`Team ${team.teamName}`}>
      <strong className="team-usage-name" title={team.teamName}>
        Team {team.teamName}
      </strong>
      <ul className="team-usage-members">
        {team.members.map((member) => {
          const status = memberStatus(member, team.traced);
          return (
            <li key={member.id} className="team-usage-member" data-status={status}>
              <span className="team-usage-role" title={member.role}>
                {member.role}
              </span>
              <span className="team-usage-provider">{member.providerId}</span>
              <Pill tone={memberTone(status)}>{status}</Pill>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
