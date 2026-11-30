import { useCallback, useEffect, useState } from 'react';
import type { Team } from '@fluid-coding/contracts';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { teamsApi, teamsChangedEvent } from '../api/teams';
import { errorMessage } from '../lib/agentWorkbench';
import { resolveTeamChoice, vanishedNotice } from '../lib/teamPick';
import { useTeamChoice } from './useTeamChoice';

export type TeamPickerStatus = 'no-project' | 'loading' | 'ready' | 'error';

export interface TeamPickerController {
  status: TeamPickerStatus;
  teams: Team[];
  /** The chosen team, once it is known to exist. */
  team: Team | null;
  error: string | null;
  /** Said once when the chosen team disappeared and the picker fell back to no team. */
  notice: string | null;
  select(id: string | null): void;
  dismissNotice(): void;
  reload(): void;
}

/** Loads the project's teams for the dock picker and keeps the stored choice honest. */
export function useTeamPicker(): TeamPickerController {
  const { projectId } = useWorkspace();
  const { choice, setChoice } = useTeamChoice();
  const [teams, setTeams] = useState<Team[]>([]);
  const [status, setStatus] = useState<TeamPickerStatus>(projectId === null ? 'no-project' : 'loading');
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [revision, setRevision] = useState(0);

  useEffect(() => {
    if (projectId === null) return undefined;
    let active = true;
    const load = () => {
      teamsApi
        .list()
        .then((loaded) => {
          if (!active) return;
          setTeams(loaded);
          setError(null);
          setStatus('ready');
        })
        .catch((cause: unknown) => {
          if (!active) return;
          setError(errorMessage(cause));
          setStatus('error');
        });
    };
    setStatus('loading');
    load();
    // Saving on the Teams page reaches the dock without a reload.
    window.addEventListener(teamsChangedEvent, load);
    return () => {
      active = false;
      window.removeEventListener(teamsChangedEvent, load);
    };
  }, [projectId, revision]);

  const resolution = status === 'ready' ? resolveTeamChoice(choice, teams) : { kind: 'none' as const };
  const vanishedId = resolution.kind === 'vanished' ? resolution.id : null;
  useEffect(() => {
    if (vanishedId === null) return;
    setChoice(null);
    setNotice(vanishedNotice(vanishedId));
  }, [vanishedId, setChoice]);

  const select = useCallback(
    (id: string | null) => {
      setNotice(null);
      setChoice(id);
    },
    [setChoice],
  );
  const reload = useCallback(() => setRevision((current) => current + 1), []);
  const dismissNotice = useCallback(() => setNotice(null), []);

  return {
    status: projectId === null ? 'no-project' : status,
    teams,
    team: resolution.kind === 'team' ? resolution.team : null,
    error,
    notice,
    select,
    dismissNotice,
    reload,
  };
}
