import { useEffect, useState } from 'react';
import { reviewApi } from '../../api/review';
import { useReloadWorkspace } from '../../app/WorkspaceDataProvider';

/** Points the views at the review target named in the URL, then reloads them. Returns the failure, if any. */
export function useReviewFromQuery(branch: string | null): string | null {
  const reloadWorkspace = useReloadWorkspace();
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (branch === null) return undefined;
    let active = true;
    setError(null);
    reviewApi
      .select(branch)
      .then(() => reloadWorkspace())
      .catch((reason: unknown) => {
        if (active) setError(reason instanceof Error ? reason.message : 'Could not open the review.');
      });
    return () => {
      active = false;
    };
  }, [branch, reloadWorkspace]);

  return error;
}
