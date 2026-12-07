import { useCallback, useEffect, useRef, useState } from 'react';
import type { LedgerOp, PluginFindings } from '@fluid-coding/contracts';
import { ledgerApi } from '../../../api/ledger';
import { codeOf, readLedger, writeLedger, type Ledger } from './ledgerFlow';
import { applyOptimistic, describeFailure, ledgerCodeText } from './model';

export type { Ledger } from './ledgerFlow';

export type LedgerState = { phase: 'loading' } | { phase: 'error'; message: string; details: string | null } | ({ phase: 'ready' } & Ledger);

export interface Notice {
  tone: 'error' | 'info';
  text: string;
  details?: string | null;
  /** The list is stale after a successful write: offers "Refresh". */
  refresh?: boolean;
}

export interface LedgerController {
  state: LedgerState;
  /** Writes pending: the controls stay usable, the status line says "Saving". */
  saving: boolean;
  notice: Notice | null;
  /** The ledger file was unreadable and was set aside at the first read of this visit. */
  recovered: boolean;
  apply: (ops: LedgerOp[], done?: string) => void;
  refresh: () => void;
  reload: () => void;
  dismissNotice: () => void;
}

const failure = (error: unknown, what: 'save' | 'read') => {
  const code = codeOf(error);
  return describeFailure(error, what, code ? ledgerCodeText(code, '') || null : null);
};

/**
 * The ledger of one `findings` answer: the ledger (verdicts, revision) and the view the server computes
 * from it. A write is optimistic (the verdict shows at once), guarded by `ifRevision`, and rolled back
 * with a message when refused; on a revision conflict both are read again. A write that succeeded keeps
 * its mark even when the refresh of the list fails. Writes are sent one at a time.
 */
export function useFindingsLedger(answer: PluginFindings): LedgerController {
  const [state, setState] = useState<LedgerState>({ phase: 'loading' });
  const [saving, setSaving] = useState(0);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [recovered, setRecovered] = useState(false);
  const [round, setRound] = useState(0);
  const confirmed = useRef<Ledger | null>(null);
  const queue = useRef<Promise<void>>(Promise.resolve());
  const live = useRef(true);

  const adopt = useCallback((next: Ledger) => {
    confirmed.current = next;
    // Set aside once, then the file reads fine: the notice must outlive the later responses.
    if (next.ledger.recovered) setRecovered(true);
    setState({ phase: 'ready', ...next });
  }, []);

  const load = useCallback(() => {
    readLedger(ledgerApi, answer).then(
      (next) => live.current && adopt(next),
      (error: unknown) => {
        if (!live.current) return;
        const f = failure(error, 'read');
        setState({ phase: 'error', message: f.text, details: f.details });
      },
    );
  }, [answer, adopt]);

  useEffect(() => {
    live.current = true;
    setState({ phase: 'loading' });
    load();
    return () => {
      live.current = false;
    };
  }, [load, round]);

  const refresh = useCallback(() => {
    const base = confirmed.current;
    if (!base) return;
    ledgerApi.view(answer).then(
      (view) => {
        if (!live.current) return;
        adopt({ ledger: base.ledger, view });
        setNotice(null);
      },
      (error: unknown) => {
        if (!live.current) return;
        const f = failure(error, 'read');
        setNotice({ tone: 'error', text: `The list could not be refreshed. ${f.text}`, details: f.details, refresh: true });
      },
    );
  }, [answer, adopt]);

  const write = useCallback(
    async (ops: LedgerOp[], done: string | undefined) => {
      const base = confirmed.current;
      if (!base || !live.current) return;
      const outcome = await writeLedger(ledgerApi, answer, base.ledger.revision, ops);
      if (!live.current) return;
      if (outcome.kind === 'ok') {
        adopt({ ledger: outcome.ledger, view: outcome.view });
        if (done) setNotice({ tone: 'info', text: done });
      } else if (outcome.kind === 'saved') {
        // Saved: keep the mark and the new revision; only the list is stale.
        adopt({ ledger: outcome.ledger, view: base.view });
        const f = failure(outcome.error, 'read');
        setNotice({ tone: 'error', text: `Saved, but the list could not be refreshed. ${f.text}`, details: f.details, refresh: true });
      } else {
        const f = failure(outcome.error, 'save');
        setNotice({ tone: 'error', text: f.text, details: f.details });
        if (outcome.code === 'revision_conflict') load();
        else setState({ phase: 'ready', ...base });
      }
    },
    [answer, load, adopt],
  );

  const apply = useCallback(
    (ops: LedgerOp[], done?: string) => {
      setState((current) => (current.phase === 'ready' ? { ...current, ledger: applyOptimistic(current.ledger, ops) } : current));
      setNotice(null);
      setSaving((n) => n + 1);
      queue.current = queue.current.then(() => write(ops, done)).finally(() => setSaving((n) => n - 1));
    },
    [write],
  );

  return { state, saving: saving > 0, notice, recovered, apply, refresh, reload: () => setRound((n) => n + 1), dismissNotice: () => setNotice(null) };
}
