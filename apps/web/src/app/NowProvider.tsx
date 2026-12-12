import type { ReactNode } from 'react';
import { useNowSource } from '../pages/now/useNowSource';
import { NowContext } from './nowContext';

/** One `/api/now` request loop for the whole shell: the rail, Home and the dock read the same data. */
export function NowProvider({ children }: { children: ReactNode }) {
  const controller = useNowSource(true);
  return <NowContext.Provider value={controller}>{children}</NowContext.Provider>;
}
