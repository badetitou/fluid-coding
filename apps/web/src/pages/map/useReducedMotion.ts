import { useEffect, useState } from 'react';

const QUERY = '(prefers-reduced-motion: reduce)';

function list(): MediaQueryList | null {
  return typeof window !== 'undefined' && typeof window.matchMedia === 'function' ? window.matchMedia(QUERY) : null;
}

/** Whether the reader asked the system for less motion; false where matchMedia is missing. */
export function useReducedMotion(): boolean {
  const [reduced, setReduced] = useState(() => list()?.matches ?? false);
  useEffect(() => {
    const media = list();
    if (!media) return undefined;
    const update = () => setReduced(media.matches);
    media.addEventListener('change', update);
    return () => media.removeEventListener('change', update);
  }, []);
  return reduced;
}
