import { useEffect, useState } from 'react';
import type { Team } from '@fluid-coding/contracts';
import { teamsApi } from '../../api/teams';
import { runnableTeams } from './model';

/**
 * Read-only list of teams that can run; `null` while loading. A load failure yields none, so Start
 * work stays single agent.
 */
export function useStartTeams(): Team[] | null {
  const [teams, setTeams] = useState<Team[] | null>(null);
  useEffect(() => {
    let active = true;
    teamsApi
      .list()
      .then((list) => {
        if (active) setTeams(runnableTeams(list));
      })
      .catch(() => {
        if (active) setTeams([]);
      });
    return () => {
      active = false;
    };
  }, []);
  return teams;
}
