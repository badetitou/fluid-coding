import { useCallback, useEffect, useRef, useState } from 'react';
import type { FindingVerification, PluginFindings } from '@fluid-coding/contracts';
import { ApiRequestError } from '../../../api/client';
import { ledgerApi } from '../../../api/ledger';
import { describeFailure, summariseVerify, verifyCodeText, type Failure, type VerifySummary } from './model';

export interface VerificationController {
  /** Results of this page visit by finding id; nothing stores them on the server. */
  results: ReadonlyMap<string, FindingVerification>;
  /** Ids being verified now (empty when idle). */
  running: ReadonlySet<string>;
  summary: VerifySummary | null;
  error: Failure | null;
  run: (ids: string[]) => void;
  clearError: () => void;
}

const NONE: ReadonlySet<string> = new Set();

/** POST /api/review/verify for some findings. One run at a time: the server allows one per project. */
export function useVerification(answer: PluginFindings): VerificationController {
  const [results, setResults] = useState<ReadonlyMap<string, FindingVerification>>(() => new Map());
  const [running, setRunning] = useState<ReadonlySet<string>>(NONE);
  const [summary, setSummary] = useState<VerifySummary | null>(null);
  const [error, setError] = useState<Failure | null>(null);
  const live = useRef(true);
  const busy = useRef(false);

  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);

  const run = useCallback(
    (ids: string[]) => {
      if (busy.current || ids.length === 0) return;
      busy.current = true;
      setRunning(new Set(ids));
      setError(null);
      ledgerApi.verify(answer, ids).then(
        (response) => {
          if (!live.current) return;
          setResults((current) => new Map([...current, ...response.results.map((r) => [r.id, r] as const)]));
          setSummary(summariseVerify(response));
        },
        (cause: unknown) => {
          if (!live.current) return;
          const code = cause instanceof ApiRequestError ? cause.code : null;
          setError(describeFailure(cause, 'verify', code ? verifyCodeText(code, '') || null : null));
        },
      ).finally(() => {
        busy.current = false;
        if (live.current) setRunning(NONE);
      });
    },
    [answer],
  );

  return { results, running, summary, error, run, clearError: () => setError(null) };
}
