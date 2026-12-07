import { useEffect } from 'react';
import { isShortcutBlocked } from './model';

const overlaySelector = '[role="dialog"], [role="alertdialog"], [role="menu"], [aria-modal="true"], dialog[open]';

/** `n` jumps to the next unviewed file. Ignored while typing, held down, with a modifier, over a dialog or menu, or when `enabled` is false. */
export function useNextUnviewedKey(enabled: boolean, onNext: () => void): void {
  useEffect(() => {
    if (!enabled) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'n' || event.defaultPrevented) return;
      const overlayOpen = document.querySelector(overlaySelector) !== null;
      const { target, metaKey, ctrlKey, altKey, repeat } = event;
      if (isShortcutBlocked({ target, metaKey, ctrlKey, altKey, repeat, overlayOpen })) return;
      event.preventDefault();
      onNext();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [enabled, onNext]);
}
