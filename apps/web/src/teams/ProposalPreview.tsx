import type { Team } from '@fluid-coding/contracts';
import { Pill, type PillTone } from '../components/Pill';
import { diffLabel, diffTeams, hasChanges, memberDiffText, type DiffKind } from './assistantModel';

const TONE: Record<DiffKind, PillTone> = {
  added: 'good',
  changed: 'warn',
  removed: 'danger',
  same: 'neutral',
};

interface Props {
  current: Team[];
  proposal: Team[];
  busy: boolean;
  onAccept(): void;
  onReject(): void;
}

/** Proposed teams marked against the current ones. Nothing is saved until Accept. */
export function ProposalPreview({ current, proposal, busy, onAccept, onReject }: Props) {
  const diff = diffTeams(current, proposal);
  const changed = hasChanges(diff);
  return (
    <section className="proposal" aria-label="Proposed teams">
      <h3 className="proposal-title">Proposed teams</h3>
      {!changed ? (
        <p className="settings-note">This proposal matches the current teams.</p>
      ) : null}
      <ul className="proposal-teams">
        {diff.map((team) => (
          <li key={team.id} className={`proposal-team is-${team.kind}`}>
            <div className="proposal-team-head">
              <strong className="proposal-name">{team.name || 'unnamed team'}</strong>
              <Pill tone={TONE[team.kind]}>{diffLabel(team.kind)}</Pill>
            </div>
            <ul className="proposal-members">
              {team.members.map((member) => (
                <li key={member.member.id} className={`proposal-member is-${member.kind}`}>
                  <span className="proposal-mark">{diffLabel(member.kind)}</span>
                  <span className="proposal-text">{memberDiffText(member)}</span>
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ul>
      <div className="team-save-row">
        <button
          type="button"
          className="btn btn-primary btn-small"
          disabled={busy || !changed}
          onClick={onAccept}
        >
          Accept and save
        </button>
        <button type="button" className="btn btn-small" disabled={busy} onClick={onReject}>
          Reject
        </button>
      </div>
    </section>
  );
}
