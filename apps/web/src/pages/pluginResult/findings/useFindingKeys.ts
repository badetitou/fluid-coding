import { useCallback, type KeyboardEvent } from 'react';
import { useNavigate } from 'react-router-dom';
import type { Verdict } from '@fluid-coding/contracts';
import { diffLink, keyAction, type Finding } from './model';

interface Handlers {
  findings: Finding[];
  onVerdict: (finding: Finding, verdict: Verdict) => void;
  onVerify: (finding: Finding) => void;
}

/** Moves focus to the finding `by` places away (J next, K previous), in the order listed on the page. */
function move(from: HTMLElement, by: 1 | -1): void {
  const cards = [...(from.closest('[data-ledger-root]')?.querySelectorAll<HTMLElement>('[data-finding]') ?? [])];
  cards[cards.indexOf(from) + by]?.focus();
}

/**
 * Keyboard shortcuts on a focused finding, handled once for the panel. A key that reaches here from a
 * button or link (Space, Enter) is left alone; letters act only when the card itself holds focus, so
 * typing never triggers a verdict by accident.
 */
export function useFindingKeys({ findings, onVerdict, onVerify }: Handlers): (event: KeyboardEvent<HTMLElement>) => void {
  const navigate = useNavigate();
  return useCallback(
    (event) => {
      const card = event.target instanceof HTMLElement && event.target.matches('[data-finding]') ? event.target : null;
      if (!card) return;
      const action = keyAction(event.key, { ctrl: event.ctrlKey, meta: event.metaKey, alt: event.altKey });
      const finding = findings.find((f) => f.id === card.dataset['finding']);
      if (!action || !finding) return;
      event.preventDefault();
      if (action.kind === 'verdict') onVerdict(finding, action.verdict);
      else if (action.kind === 'verify') onVerify(finding);
      else if (action.kind === 'open') navigate(diffLink(finding));
      else move(card, action.by);
    },
    [findings, navigate, onVerdict, onVerify],
  );
}
