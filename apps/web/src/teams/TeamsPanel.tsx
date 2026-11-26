import { useState, type FormEvent } from 'react';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { TeamCard } from './TeamCard';
import { addTeam, removeTeam } from './model';
import { useTeams } from './useTeams';
import './teams.css';

/** Settings > Agents: visual groups of agent members stored in `.fluid/teams.json`. */
export function TeamsPanel() {
  const teams = useTeams();
  const [name, setName] = useState('');
  const { draft, problems, providers } = teams;
  const blocked = Object.keys(problems).length > 0;

  const create = (event: FormEvent) => {
    event.preventDefault();
    if (!name.trim()) return;
    teams.edit(addTeam(draft, name));
    setName('');
  };

  const actions = (
    <>
      {teams.saving ? <Pill tone="accent">Saving…</Pill> : null}
      {!teams.saving && teams.saved && !teams.dirty ? <Pill tone="good">Saved</Pill> : null}
      <button
        type="button"
        className="btn btn-primary btn-small"
        disabled={!teams.dirty || teams.saving || blocked}
        onClick={teams.save}
      >
        Save teams
      </button>
    </>
  );

  let body;
  if (teams.loading) {
    body = (
      <p className="settings-note" role="status">
        Reading teams…
      </p>
    );
  } else if (teams.loadError) {
    body = (
      <div className="team-load-error">
        <p className="task-error" role="alert">
          {teams.loadError}
        </p>
        <button type="button" className="btn btn-small" onClick={teams.reload}>
          Retry
        </button>
      </div>
    );
  } else {
    body = (
      <>
        {draft.length === 0 ? (
          <p className="settings-note team-empty">
            No teams yet. A team groups agents by role, for example a developer and a reviewer.
          </p>
        ) : (
          <ul className="team-list">
            {draft.map((team) => (
              <TeamCard
                key={team.id}
                team={team}
                teams={draft}
                providers={providers}
                {...(problems[team.id] ? { problem: problems[team.id] } : {})}
                onChange={teams.edit}
                onDelete={() => teams.edit(removeTeam(draft, team.id))}
              />
            ))}
          </ul>
        )}
        <form className="team-create" onSubmit={create}>
          <input
            className="search-input"
            aria-label="New team name"
            placeholder="New team name"
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
          <button type="submit" className="btn btn-small" disabled={!name.trim()}>
            Create team
          </button>
        </form>
        {teams.saveError ? (
          <p className="task-error" role="alert">
            {teams.saveError}
          </p>
        ) : null}
      </>
    );
  }

  return (
    <Panel title="Teams" subtitle="project · saved in .fluid/teams.json" actions={actions}>
      {body}
    </Panel>
  );
}
