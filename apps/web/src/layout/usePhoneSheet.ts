import { useSyncExternalStore } from 'react';
import { PHONE_SHEET_QUERY } from './dockSheet';

function subscribe(onChange: () => void): () => void {
  const media = window.matchMedia(PHONE_SHEET_QUERY);
  media.addEventListener('change', onChange);
  return () => media.removeEventListener('change', onChange);
}

/** True where the agent chat is a full-screen sheet (upright phone or short landscape phone). */
export function usePhoneSheet(): boolean {
  return useSyncExternalStore(subscribe, () => window.matchMedia(PHONE_SHEET_QUERY).matches, () => false);
}
