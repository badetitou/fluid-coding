import { useState } from 'react';
import type { Team } from '@fluid-coding/contracts';
import { MemberEditor } from './MemberEditor';
import {
  addMember,
  draftFromMember,
  emptyMemberDraft,
  memberCountLabel,
  memberSummary,
  removeMember,
  renameTeam,
  updateMember,
  type ProviderChoice,
} from './model';

interface TeamCardProps {
  team: Team;
  providers: ProviderChoice[];
  problem?: string;
  /** Receives the whole next team list so the card stays free of list logic. */
  teams: Team[];
  onChange: (next: Team[]) => void;
  onDelete: () => void;
}

type Editing = { kind: 'new' } | { kind: 'member'; id: string } | null;

export function TeamCard({ team, providers, problem, teams, onChange, onDelete }: TeamCardProps) {
  const [editing, setEditing] = useState<Editing>(null);
  const member = editing?.kind === 'member' ? team.members.find((m) => m.id === editing.id) : null;

  return (
    <li className="team-card">
      <header className="team-card-head">
        <input
          className="search-input team-name"
          aria-label={`Team name for ${team.name || 'unnamed team'}`}
          value={team.name}
          onChange={(event) => onChange(renameTeam(teams, team.id, event.target.value))}
        />
        <span className="team-count">{memberCountLabel(team.members.length)}</span>
        <button
          type="button"
          className="btn btn-small"
          aria-label={`Delete team ${team.name}`}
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
      <ul className="team-members" aria-label={`Members of ${team.name}`}>
        {team.members.map((item) => (
          <li key={item.id} className="team-member">
            <button
              type="button"
              className="chip team-chip"
              title={item.instructions ?? memberSummary(item)}
              aria-label={`Edit ${memberSummary(item)}`}
              onClick={() => setEditing({ kind: 'member', id: item.id })}
            >
              <strong>{item.role}</strong>
              <span>{item.providerId}</span>
              {item.model ? <span>{item.model}</span> : null}
            </button>
            <button
              type="button"
              className="team-chip-remove"
              aria-label={`Remove ${item.role} from ${team.name}`}
              onClick={() => onChange(removeMember(teams, team.id, item.id))}
            >
              ×
            </button>
          </li>
        ))}
      </ul>
      {member ? (
        <MemberEditor
          initial={draftFromMember(member)}
          providers={providers}
          submitLabel="Update member"
          onCancel={() => setEditing(null)}
          onSubmit={(draft) => {
            onChange(updateMember(teams, team.id, member.id, draft));
            setEditing(null);
          }}
        />
      ) : editing?.kind === 'new' ? (
        <MemberEditor
          initial={emptyMemberDraft(providers[0]?.id)}
          providers={providers}
          submitLabel="Add member"
          onCancel={() => setEditing(null)}
          onSubmit={(draft) => {
            onChange(addMember(teams, team.id, draft));
            setEditing(null);
          }}
        />
      ) : (
        <button type="button" className="btn btn-small team-add" onClick={() => setEditing({ kind: 'new' })}>
          + Add member
        </button>
      )}
    </li>
  );
}
