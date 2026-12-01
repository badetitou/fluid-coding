import { useEffect, useState } from 'react';
import { codingApi } from '../api/coding';
import { agentTurnFinishedEvent, taskWorkStartedEvent } from '../lib/agentEvents';
import { hasLiveRun, taskRuns, type TaskRunsByKey } from '../lib/taskRun';

/** While a run is moving, the summary list is read again this often so Waiting shows up. */
const LIVE_REFRESH_MS = 5000;

export interface TaskRunsState {
  runs: TaskRunsByKey;
  error: string | null;
}

/**
 * One read of the chat summaries for the whole board (#207): on a board reload, when work starts or
 * a turn ends, and on a slow timer only while some card shows a run still moving.
 */
export function useTaskRuns(refreshToken: number): TaskRunsState {
  const [state, setState] = useState<TaskRunsState>({ runs: {}, error: null });
  const [tick, setTick] = useState(0);

  useEffect(() => {
    let active = true;
    codingApi.chatSessions().then(
      (sessions) => {
        if (active) setState({ runs: taskRuns(sessions), error: null });
      },
      (reason: unknown) => {
        // The last known pills stay; the page says why they may be stale.
        const message = reason instanceof Error ? reason.message : 'the conversations could not be read';
        if (active) setState((current) => ({ runs: current.runs, error: message }));
      },
    );
    return () => {
      active = false;
    };
  }, [refreshToken, tick]);

  useEffect(() => {
    const reload = () => setTick((value) => value + 1);
    window.addEventListener(agentTurnFinishedEvent, reload);
    window.addEventListener(taskWorkStartedEvent, reload);
    return () => {
      window.removeEventListener(agentTurnFinishedEvent, reload);
      window.removeEventListener(taskWorkStartedEvent, reload);
    };
  }, []);

  const live = hasLiveRun(state.runs);
  useEffect(() => {
    if (!live) return undefined;
    const timer = window.setTimeout(() => setTick((value) => value + 1), LIVE_REFRESH_MS);
    return () => window.clearTimeout(timer);
  }, [live, state]);

  return state;
}
