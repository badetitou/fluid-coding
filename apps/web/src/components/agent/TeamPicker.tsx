import { Link } from 'react-router-dom';
import type { TeamPickerController } from '../../hooks/useTeamPicker';
import { leadLabel } from '../../lib/teamPick';

interface TeamPickerProps { picker: TeamPickerController; }

/** Chips for the dock's chat row: the team select, who leads, and a one-time "team vanished" note.
 *  "No team" is the default and runs the single agent chosen by the provider and model chips. */
export function TeamPicker({ picker }: TeamPickerProps) {
  const { team, notice } = picker;
  return (
    <>
      <TeamSelect picker={picker} />
      {team ? (
        <span className="composer-chip composer-chip-lead" title={`${leadLabel(team)}. The lead delegates to the other members.`}>
          <span className="composer-chip-text">{leadLabel(team)}</span>
        </span>
      ) : null}
      {notice ? (
        <span className="composer-chip composer-chip-warn" role="status">
          <span className="composer-chip-text" title={notice}>{notice}</span>
          <button type="button" aria-label="Dismiss the team notice" onClick={picker.dismissNotice}>×</button>
        </span>
      ) : null}
    </>
  );
}

function TeamSelect({ picker }: TeamPickerProps) {
  const { status, teams, team, error } = picker;
  if (status === 'error') {
    return (
      <button type="button" className="composer-chip composer-chip-team-retry" onClick={picker.reload}
        title={`Teams could not be loaded: ${error ?? 'unknown error'}. A team chosen earlier is still sent. Click to retry.`}>
        teams unavailable ↻
      </button>
    );
  }
  if (status === 'ready' && teams.length === 0) {
    return (
      <Link className="composer-chip composer-chip-team-empty" to="/teams"
        title="No teams in this project yet. Open the Teams page to create one.">
        no teams · create
      </Link>
    );
  }
  const disabled = status !== 'ready';
  const reason = status === 'no-project' ? 'Teams need a configured project' : status === 'loading' ? 'Loading teams…' : undefined;
  return (
    <label className="composer-chip composer-chip-select" data-kind="team" data-active={Boolean(team)}
      title={reason ?? (team ? `Team: ${team.name}` : 'Run with a team instead of one agent')}>
      <select aria-label="Team" value={team?.id ?? ''} disabled={disabled}
        onChange={(event) => picker.select(event.target.value || null)}>
        <option value="">{status === 'loading' ? 'teams…' : 'No team'}</option>
        {teams.map((item) => <option key={item.id} value={item.id} title={item.name}>{item.name || item.id}</option>)}
      </select>
    </label>
  );
}
