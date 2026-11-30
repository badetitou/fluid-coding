import { useState } from 'react';
import { settleChoice, SINGLE_AGENT, teamOptionLabel } from './model';
import { useStartTeams } from './useStartTeams';

interface StartWorkProps {
  taskKey: string;
  onStart: (key: string, team?: string) => void;
}

/** Start work with a compact team select; no select when no team can run (or teams failed to load). */
export function StartWork({ taskKey, onStart }: StartWorkProps) {
  const loaded = useStartTeams();
  const teams = loaded ?? [];
  const [picked, setPicked] = useState<string | null>(null);
  const choice = settleChoice(picked, teams);
  const label = teams.find((team) => team.id === choice)?.name ?? 'the Fluid Agent';
  return (
    <>
      {teams.length > 0 ? (
        <select
          className="field-select start-work-team"
          aria-label="Team to run"
          value={choice}
          onChange={(event) => setPicked(event.target.value)}
        >
          {teams.map((team) => (
            <option key={team.id} value={team.id}>
              {teamOptionLabel(team)}
            </option>
          ))}
          <option value={SINGLE_AGENT}>Single agent</option>
        </select>
      ) : null}
      <button
        type="button"
        className="btn btn-small"
        // Before the teams load, the server's default (the first team) applies.
        onClick={() => onStart(taskKey, loaded === null ? undefined : teams.length > 0 ? choice : SINGLE_AGENT)}
        title={`Create an isolated worktree and run ${choice === SINGLE_AGENT ? 'the Fluid Agent' : label} on this brief`}
      >
        Start work
      </button>
    </>
  );
}
