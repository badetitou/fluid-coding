import { useEffect, useState } from 'react';
import { apiMode } from '../api/client';
import { modelApi } from '../api/model';
import { isProcessing, nextPollDelay } from './modelProgressModel';

/**
 * Whether the project's Model is processing a version, read from `/api/model/status`, which never waits for
 * a build. Demo mode has no server to ask, so it never polls and never reports processing.
 */
export function useModelProcessing(): boolean {
  const [processing, setProcessing] = useState(false);

  useEffect(() => {
    if (apiMode === 'mock') return undefined;
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;

    const poll = () => {
      modelApi
        .status()
        .then((status) => {
          if (!live) return;
          setProcessing(isProcessing(status.state));
          timer = setTimeout(poll, nextPollDelay(status.state));
        })
        .catch(() => {
          // A failed status request is not a build in progress: hide the spinner and try again later.
          if (!live) return;
          setProcessing(false);
          timer = setTimeout(poll, nextPollDelay(null));
        });
    };

    poll();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, []);

  return processing;
}
