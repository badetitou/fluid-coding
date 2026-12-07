import { useEffect, useState } from 'react';

const QUERY = '(max-width: 720px)';

function media(): MediaQueryList | null {
  return typeof window !== 'undefined' && typeof window.matchMedia === 'function' ? window.matchMedia(QUERY) : null;
}

/** Whether the viewport is narrow (the shell's phone breakpoint). False where matchMedia is missing. */
export function useNarrow(): boolean {
  const [narrow, setNarrow] = useState(() => media()?.matches ?? false);
  useEffect(() => {
    const list = media();
    if (!list) return undefined;
    const update = () => setNarrow(list.matches);
    update();
    list.addEventListener('change', update);
    return () => list.removeEventListener('change', update);
  }, []);
  return narrow;
}
