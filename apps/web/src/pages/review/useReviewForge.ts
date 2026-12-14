import { useCallback, useEffect, useState } from 'react';
import { pullRequestOffer } from '../../api/taskPullRequests';
import type { ForgeLookup } from './model';

interface ReviewForge {
  lookup: ForgeLookup;
  /** Asks again; an unreadable status goes back to loading, a known one is replaced when the answer lands. */
  retry: () => void;
}

/**
 * The forge of the reviewed task's project and the request already open for its branch. A failed
 * read is `unavailable`, never "no request": the bar must not offer to open a duplicate.
 */
export function useReviewForge(taskKey: string | undefined): ReviewForge {
  const [answer, setAnswer] = useState<{ key: string; lookup: ForgeLookup } | null>(null);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (!taskKey) return;
    let active = true;
    pullRequestOffer(taskKey).then(
      (offer) => {
        if (active) setAnswer({ key: taskKey, lookup: { status: 'ready', provider: offer.provider, existing: offer.existing } });
      },
      () => {
        if (active) setAnswer({ key: taskKey, lookup: { status: 'unavailable' } });
      },
    );
    return () => {
      active = false;
    };
  }, [taskKey, attempt]);
  const retry = useCallback(() => {
    setAnswer((current) => (current?.lookup.status === 'unavailable' ? null : current));
    setAttempt((count) => count + 1);
  }, []);
  const lookup: ForgeLookup = answer && answer.key === taskKey ? answer.lookup : { status: 'loading' };
  return { lookup, retry };
}
