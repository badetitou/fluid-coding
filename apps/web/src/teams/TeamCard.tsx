import { useState } from 'react';
import type { Team } from '@fluid-coding/contracts';
import { MemberEditor } from './MemberEditor';
import { useCardFocus } from './useCardFocus';
import { Icon } from '../components/Icon';
import {
  addMember,
  draftFromMember,
  emptyMemberDraft,
  memberCountLabel,
  memberSummary,
  removeMember,
  renameTeam,
  teamTag,
  updateMember,
  type ProviderChoice,
} from './model';

interface TeamCardProps {
  team: Team;
  providers: ProviderChoice[];
  problem?: string;
  /** True while a save is in flight: every editing control is disabled. */
  locked: boolean;
  teams: Team[];
  onChange: (next: Team[]) => void;
  onDelete: () => void;
}

type Editing = { kind: 'new' } | { kind: 'member'; id: string } | null;

export function TeamCard({
  team,
  providers,
  problem,
  locked,
  teams,
  onChange,
  onDelete,
}: TeamCardProps) {
  const [editing, setEditing] = useState<Editing>(null);
  const [name, setName] = useState(team.name);
  const tag = teamTag(teams, team.id);
  const member = editing?.kind === 'member' ? team.members.find((m) => m.id === editing.id) : null;
  const { cardRef, focusNext } = useCardFocus([editing, team.members]);
  const removeChip = (id: string) => {
    const index = team.members.findIndex((m) => m.id === id);
    // The next chip takes this index; the last one falls back to "+ Add member".
    focusNext.current = `.team-member:nth-child(${index + 1}) .team-chip`;
    onChange(removeMember(teams, team.id, id));
  };

  const closeEditor = (chipId?: string) => {
    focusNext.current = chipId ? `[data-member="${chipId}"] .team-chip` : '.team-add';
    setEditing(null);
  };

  return (
    <li className="team-card" ref={cardRef}>
      <header className="team-card-head">
        <input
          className="search-input team-name"
          aria-label={`Team name for team ${tag}`}
          value={name}
          disabled={locked}
          onChange={(event) => {
            setName(event.target.value);
            onChange(renameTeam(teams, team.id, event.target.value));
          }}
        />
        <span className="team-count">{memberCountLabel(team.members.length)}</span>
        <button
          type="button"
          className="btn btn-small"
          aria-label={`Delete team ${tag}`}
          disabled={locked}
          onClick={onDelete}
        >
          Delete
        </button>
      </header>
      {problem ? (
        <p className="task-error" role="alert">
          {problem}
        </p>
      ) : null}
      <ul className="team-members" aria-label={`Members of team ${tag}`}>
        {team.members.map((item) => (
          <li key={item.id} className="team-member" data-member={item.id}>
            <button
              type="button"
              className="chip team-chip"
              title={item.instructions ?? memberSummary(item)}
              aria-label={`Edit ${memberSummary(item)}`}
              disabled={locked}
              onClick={() => setEditing({ kind: 'member', id: item.id })}
            >
              <strong>{item.role}</strong>
              <span>{item.providerId}</span>
              {item.model ? <span>{item.model}</span> : null}
            </button>
            <button
              type="button"
              className="team-chip-remove"
              aria-label={`Remove ${item.role} from team ${tag}`}
              disabled={locked}
              onClick={() => removeChip(item.id)}
            >
              <Icon name="close" size={12} />
            </button>
          </li>
        ))}
      </ul>
      {member ? (
        <MemberEditor
          initial={draftFromMember(member)}
          providers={providers}
          submitLabel="Update member"
          locked={locked}
          onCancel={() => closeEditor(member.id)}
          onSubmit={(draft) => {
            onChange(updateMember(teams, team.id, member.id, draft));
            closeEditor(member.id);
          }}
        />
      ) : editing?.kind === 'new' ? (
        <MemberEditor
          initial={emptyMemberDraft(providers[0]?.id)}
          providers={providers}
          submitLabel="Add member"
          locked={locked}
          onCancel={() => closeEditor()}
          onSubmit={(draft) => {
            onChange(addMember(teams, team.id, draft));
            closeEditor();
          }}
        />
      ) : (
        <button
          type="button"
          className="btn btn-small team-add"
          disabled={locked}
          onClick={() => setEditing({ kind: 'new' })}
        >
          + Add member
        </button>
      )}
    </li>
  );
}
