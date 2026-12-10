import { lazy, Suspense, useEffect, useSyncExternalStore } from 'react';
import { useLocation } from 'react-router-dom';
import { closeAllInspector, getState, subscribe } from './store';

// The window, the menu and their styles are one chunk, fetched the first time something opens.
const InspectorRoot = lazy(() => import('./InspectorRoot'));

/** Mounted once in the shell. Renders nothing, and loads nothing, until a view calls `inspect` or `openEntityMenu`. */
export function InspectorHost() {
  const { target, menu } = useSyncExternalStore(subscribe, getState, getState);
  const { pathname } = useLocation();
  // A route change closes the inspector. The host remounts with the project (the data provider is keyed
  // by project id), so its unmount closes it on a project change too.
  useEffect(() => closeAllInspector, []);
  useEffect(() => closeAllInspector(), [pathname]);
  if (!target && !menu) return null;
  return (
    <Suspense fallback={null}>
      <InspectorRoot />
    </Suspense>
  );
}
