import { useCallback, useEffect, useRef, useState } from 'react';
import type { LedgerFindings, LedgerOp, LedgerResponse, PluginFindings } from '@fluid-coding/contracts';
import { ledgerApi } from '../../../api/ledger';
import { ApiRequestError } from '../../../api/client';
import { applyOptimistic, ledgerCodeText } from './model';

export interface Ledger {
  ledger: LedgerResponse;
  view: LedgerFindings;
}

export type LedgerState = { phase: 'loading' } | { phase: 'error'; message: string } | ({ phase: 'ready' } & Ledger);

export interface Notice {
  tone: 'error' | 'info';
  text: string;
}

export interface LedgerController {
  state: LedgerState;
  /** Writes pending: the controls stay usable, the status line says "Saving". */
  saving: boolean;
  notice: Notice | null;
  apply: (ops: LedgerOp[], done?: string) => void;
  reload: () => void;
  dismissNotice: () => void;
}

const reason = (error: unknown) => (error instanceof Error ? error.message : String(error));
const codeOf = (error: unknown) => (error instanceof ApiRequestError ? error.code : null);

async function fetchBoth(answer: PluginFindings): Promise<Ledger> {
  const [ledger, view] = await Promise.all([ledgerApi.get(), ledgerApi.view(answer)]);
  return { ledger, view };
}

/**
 * The ledger of one `findings` answer: the ledger (verdicts, revision) and the view the server computes
 * from it. A write is optimistic (the verdict shows at once), guarded by `ifRevision`, and rolled back
 * with a message when refused; on a revision conflict both are read again. Writes are sent one at a time.
 */
export function useFindingsLedger(answer: PluginFindings): LedgerController {
  const [state, setState] = useState<LedgerState>({ phase: 'loading' });
  const [saving, setSaving] = useState(0);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [round, setRound] = useState(0);
  const confirmed = useRef<Ledger | null>(null);
  const queue = useRef<Promise<void>>(Promise.resolve());
  const live = useRef(true);

  const load = useCallback(() => {
    fetchBoth(answer).then(
      (next) => {
        if (!live.current) return;
        confirmed.current = next;
        setState({ phase: 'ready', ...next });
      },
      (error: unknown) => live.current && setState({ phase: 'error', message: ledgerCodeText(codeOf(error), reason(error)) }),
    );
  }, [answer]);

  useEffect(() => {
    live.current = true;
    setState({ phase: 'loading' });
    load();
    return () => {
      live.current = false;
    };
  }, [load, round]);

  const write = useCallback(
    async (ops: LedgerOp[], done: string | undefined) => {
      const base = confirmed.current;
      if (!base || !live.current) return;
      try {
        const ledger = await ledgerApi.put({ ifRevision: base.ledger.revision, ops });
        const view = await ledgerApi.view(answer);
        if (!live.current) return;
        confirmed.current = { ledger, view };
        setState({ phase: 'ready', ledger, view });
        if (done) setNotice({ tone: 'info', text: done });
      } catch (error) {
        if (!live.current) return;
        const code = codeOf(error);
        setNotice({ tone: 'error', text: ledgerCodeText(code, `The change was not saved: ${reason(error)}`) });
        if (code === 'revision_conflict') load();
        else setState({ phase: 'ready', ...base });
      }
    },
    [answer, load],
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

  return { state, saving: saving > 0, notice, apply, reload: () => setRound((n) => n + 1), dismissNotice: () => setNotice(null) };
}
