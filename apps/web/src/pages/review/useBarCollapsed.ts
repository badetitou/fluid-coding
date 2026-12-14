import { useCallback, useState } from 'react';
import { decisionBarStorageKey, parseCollapsed, serializeCollapsed } from './model';

function read(): boolean {
  try {
    return parseCollapsed(window.localStorage.getItem(decisionBarStorageKey));
  } catch (cause) {
    console.warn('Could not read the decision bar state; showing it expanded.', cause);
    return false;
  }
}

/** Browser-local preference: the last collapsed state the user chose. */
export function useBarCollapsed(): [boolean, (next: boolean) => void] {
  const [collapsed, setCollapsed] = useState(() => (typeof window === 'undefined' ? false : read()));
  const choose = useCallback((next: boolean) => {
    setCollapsed(next);
    try {
      window.localStorage.setItem(decisionBarStorageKey, serializeCollapsed(next));
    } catch (cause) {
      console.warn('Could not remember the decision bar state.', cause);
    }
  }, []);
  return [collapsed, choose];
}
