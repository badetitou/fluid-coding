import { useEffect, useState } from 'react';
import { pullRequestOffer } from '../../api/taskPullRequests';
import type { ForgeProvider } from './model';

/**
 * The forge with a connected account for the reviewed task's project. While the answer is unknown, or
 * when it cannot be read, there is no forge: the bar keeps the local merge, which never reaches the network.
 */
export function useReviewForge(taskKey: string | undefined): ForgeProvider | null {
  const [forge, setForge] = useState<{ key: string; provider: ForgeProvider | null } | null>(null);
  useEffect(() => {
    if (!taskKey) return;
    let active = true;
    pullRequestOffer(taskKey).then(
      (offer) => {
        if (active) setForge({ key: taskKey, provider: offer.provider });
      },
      () => {
        if (active) setForge({ key: taskKey, provider: null });
      },
    );
    return () => {
      active = false;
    };
  }, [taskKey]);
  return forge && forge.key === taskKey ? forge.provider : null;
}
