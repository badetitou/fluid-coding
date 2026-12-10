import { useSyncExternalStore } from 'react';

/** The rail becomes a bottom bar of four slots at this width (see stage-nav.css). */
const QUERY = '(max-width: 720px)';

function subscribe(onChange: () => void): () => void {
  const media = window.matchMedia(QUERY);
  media.addEventListener('change', onChange);
  return () => media.removeEventListener('change', onChange);
}

const snapshot = () => window.matchMedia(QUERY).matches;

/** True on a phone-width window, where the rail is a bottom bar and the More menu opens upward. */
export function useNarrowRail(): boolean {
  return useSyncExternalStore(subscribe, snapshot, () => false);
}
