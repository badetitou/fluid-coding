import { useEffect } from 'react';
import { isShortcutBlocked } from './model';

/** `n` jumps to the next unviewed file. Ignored while typing, with a modifier, or when `enabled` is false. */
export function useNextUnviewedKey(enabled: boolean, onNext: () => void): void {
  useEffect(() => {
    if (!enabled) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'n' || event.defaultPrevented || isShortcutBlocked(event)) return;
      event.preventDefault();
      onNext();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [enabled, onNext]);
}
