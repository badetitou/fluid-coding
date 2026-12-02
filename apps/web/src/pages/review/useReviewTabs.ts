import { useEffect, useState } from 'react';
import type { ReviewTabCatalog } from '@fluid-coding/contracts';
import { reviewTabs } from '../../api/reviewTabs';

export interface ReviewTabsState {
  catalog: ReviewTabCatalog | null;
  error: string | null;
}

/** Loads the tab catalog once per review page mount. */
export function useReviewTabs(): ReviewTabsState {
  const [state, setState] = useState<ReviewTabsState>({ catalog: null, error: null });
  useEffect(() => {
    let live = true;
    reviewTabs().then(
      (catalog) => {
        if (live) setState({ catalog, error: null });
      },
      (error: unknown) => {
        if (live) setState({ catalog: null, error: error instanceof Error ? error.message : String(error) });
      },
    );
    return () => {
      live = false;
    };
  }, []);
  return state;
}
