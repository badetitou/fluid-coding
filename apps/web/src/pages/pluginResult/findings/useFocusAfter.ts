import { useCallback, useEffect, useRef } from 'react';
import type { LedgerFindings } from '@fluid-coding/contracts';
import { resolveFocus, type FocusTarget } from './model';

/** The element a resolved target names, if it is on the page. */
function elementOf(target: FocusTarget): HTMLElement | undefined {
  const all = (selector: string) => [...document.querySelectorAll<HTMLElement>(selector)];
  if (target.kind === 'finding') return all('[data-finding]').find((el) => el.dataset['finding'] === target.id);
  if (target.kind === 'rule') return all('[data-rule]').find((el) => el.dataset['rule'] === target.rule);
  return all('[data-focus="head"]')[0];
}

/**
 * Focus must never fall to the page body when the control that held it goes away (a card hidden by a
 * verdict, "Forget them" unmounting, Undo removing its row). A caller names a target before the change;
 * once the new view is in, the target is resolved against it (a hidden neighbour falls back to the heading).
 */
export function useFocusAfter(view: Pick<LedgerFindings, 'findings' | 'rules'> | null): (target: FocusTarget, now?: boolean) => void {
  const pending = useRef<FocusTarget | null>(null);
  useEffect(() => {
    const target = pending.current;
    if (!target || !view) return;
    pending.current = null;
    elementOf(resolveFocus(target, view))?.focus({ preventScroll: false });
  }, [view]);
  return useCallback((target, now = false) => {
    pending.current = target;
    // A control that unmounts at once cannot wait for the refresh: take focus to the target now.
    if (now) elementOf(target)?.focus({ preventScroll: true });
  }, []);
}
