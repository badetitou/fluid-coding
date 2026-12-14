import { useContext } from 'react';
import { NowContext } from '../../app/nowContext';
import { useNowSource, type NowController } from './useNowSource';

/** The shell's shared `/api/now` state; outside a `NowProvider` (isolated tests) it loads its own. */
export function useNow(): NowController {
  const shared = useContext(NowContext);
  const own = useNowSource(shared === null);
  return shared ?? own;
}
