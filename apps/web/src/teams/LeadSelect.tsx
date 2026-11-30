import type { Team } from '@fluid-coding/contracts';
import { leadOf, setLead } from './model';

interface LeadSelectProps {
  team: Team;
  teams: Team[];
  tag: string;
  locked: boolean;
  onChange: (next: Team[]) => void;
}

/** Chooses which member leads a run of this team; the first member is the default. */
export function LeadSelect({ team, teams, tag, locked, onChange }: LeadSelectProps) {
  const lead = leadOf(team);
  if (team.members.length < 2) return null;
  return (
    <label className="team-lead">
      <span>Lead</span>
      <select
        className="field-select"
        aria-label={`Lead of team ${tag}`}
        value={lead?.id ?? ''}
        disabled={locked}
        title="The lead runs first and delegates to the other members. The first member leads by default."
        onChange={(event) => onChange(setLead(teams, team.id, event.target.value))}
      >
        {team.members.map((member, index) => (
          <option key={member.id} value={member.id}>
            {member.role} ({member.providerId}){index === 0 ? ' · default' : ''}
          </option>
        ))}
      </select>
    </label>
  );
}
