import type { Team } from '@fluid-coding/contracts';
import { Icon } from '../components/Icon';
import { memberSummary } from './model';

interface MemberChipsProps {
  team: Team;
  tag: string;
  locked: boolean;
  /** Id of the member who leads a run: marked with a badge. */
  leadId?: string;
  onEdit: (id: string) => void;
  onRemove: (id: string) => void;
}

/** One chip per member: click to edit, the close icon to remove. The lead carries a badge. */
export function MemberChips({ team, tag, locked, leadId, onEdit, onRemove }: MemberChipsProps) {
  return (
    <ul className="team-members" aria-label={`Members of team ${tag}`}>
      {team.members.map((item) => (
        <li key={item.id} className="team-member" data-member={item.id}>
          <button
            type="button"
            className="chip team-chip"
            title={item.instructions ?? memberSummary(item)}
            aria-label={`Edit ${memberSummary(item)}`}
            disabled={locked}
            onClick={() => onEdit(item.id)}
          >
            <strong>{item.role}</strong>
            <span>{item.providerId}</span>
            {item.model ? <span>{item.model}</span> : null}
            {item.id === leadId ? <em className="team-lead-badge">lead</em> : null}
          </button>
          <button
            type="button"
            className="team-chip-remove"
            aria-label={`Remove ${item.role} from team ${tag}`}
            disabled={locked}
            onClick={() => onRemove(item.id)}
          >
            <Icon name="close" size={12} />
          </button>
        </li>
      ))}
    </ul>
  );
}
