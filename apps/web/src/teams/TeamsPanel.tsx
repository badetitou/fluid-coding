import { useEffect, useRef, useState, type FormEvent } from 'react';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { TeamCard } from './TeamCard';
import { addTeam, removeTeam } from './model';
import type { TeamsController } from './useTeams';
import './teams.css';

/** Teams view: visual groups of agent members stored in `.fluid/teams.json`. */
export function TeamsPanel({ teams }: { teams: TeamsController }) {
  const [name, setName] = useState('');
  const { draft, problems, providers } = teams;
  const nameInput = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLUListElement>(null);
  const errorRef = useRef<HTMLParagraphElement>(null);
  const focusIndex = useRef<number | null>(null);
  const blocked = Object.keys(problems).length > 0;

  // A failed save leaves the draft untouched; bring the alert into view and announce it.
  useEffect(() => {
    if (teams.saveError) errorRef.current?.focus();
  }, [teams.saveError]);

  // After a delete, focus the team that took its place, else the new-team input.
  useEffect(() => {
    const index = focusIndex.current;
    if (index === null) return;
    focusIndex.current = null;
    const names = listRef.current?.querySelectorAll<HTMLElement>('.team-name');
    (names?.[index] ?? nameInput.current)?.focus();
  }, [draft]);

  const create = (event: FormEvent) => {
    event.preventDefault();
    if (!name.trim()) return;
    teams.edit(addTeam(draft, name));
    setName('');
  };

  const saveRow = (
    <div className="team-save-row">
      <button
        type="button"
        className="btn btn-primary btn-small"
        disabled={!teams.dirty || teams.saving || blocked}
        onClick={teams.save}
      >
        Save teams
      </button>
      {teams.saving ? <Pill tone="accent">Saving…</Pill> : null}
      {!teams.saving && teams.saved && !teams.dirty ? <Pill tone="good">Saved</Pill> : null}
      {teams.saveError ? (
        <p className="task-error" role="alert" tabIndex={-1} ref={errorRef}>
          {teams.saveError}
        </p>
      ) : null}
    </div>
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
          <ul className="team-list" ref={listRef}>
            {draft.map((team, index) => (
              <TeamCard
                key={team.id}
                team={team}
                teams={draft}
                providers={providers}
                locked={teams.saving}
                {...(problems[team.id] ? { problem: problems[team.id] } : {})}
                onChange={teams.edit}
                onDelete={() => {
                  focusIndex.current = index;
                  teams.edit(removeTeam(draft, team.id));
                }}
              />
            ))}
          </ul>
        )}
        <form className="team-create" onSubmit={create}>
          <input
            className="search-input"
            aria-label="New team name"
            ref={nameInput}
            disabled={teams.saving}
            placeholder="New team name"
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
          <button type="submit" className="btn btn-small" disabled={!name.trim() || teams.saving}>
            Create team
          </button>
        </form>
        {saveRow}
      </>
    );
  }

  return (
    <Panel title="Teams" subtitle="project · saved in .fluid/teams.json">
      {body}
    </Panel>
  );
}
