import { useCallback, useRef, useState } from 'react';
import type { RulePreview, TagKind, TagRuleSpec } from '@fluid-coding/contracts';
import { ApiRequestError } from '../../api/client';
import { tagsApi } from '../../api/tags';
import { errorMessage } from '../../lib/agentWorkbench';

export type PreviewState =
  | { status: 'idle' }
  | { status: 'loading' }
  | { status: 'ready'; preview: RulePreview }
  | { status: 'indexing' }
  | { status: 'error'; message: string };

export interface RulePreviewState {
  state: PreviewState;
  /** The rule being previewed, so its row can say it is pressed. */
  ruleId: string | null;
  run: (ruleId: string, spec: TagRuleSpec, scope: TagKind[]) => void;
  clear: () => void;
}

/** Previews one unsaved rule against the Model; only the latest request is kept. */
export function useRulePreview(): RulePreviewState {
  const [state, setState] = useState<PreviewState>({ status: 'idle' });
  const [ruleId, setRuleId] = useState<string | null>(null);
  const latest = useRef(0);

  const run = useCallback((id: string, spec: TagRuleSpec, scope: TagKind[]) => {
    latest.current += 1;
    const mine = latest.current;
    setRuleId(id);
    setState({ status: 'loading' });
    tagsApi
      .preview(spec, scope)
      .then((preview: RulePreview) => {
        if (latest.current === mine) setState({ status: 'ready', preview });
      })
      .catch((cause: unknown) => {
        if (latest.current !== mine) return;
        const indexing = cause instanceof ApiRequestError && cause.code === 'model_indexing';
        setState(indexing ? { status: 'indexing' } : { status: 'error', message: errorMessage(cause) });
      });
  }, []);

  const clear = useCallback(() => {
    latest.current += 1;
    setRuleId(null);
    setState({ status: 'idle' });
  }, []);

  return { state, ruleId, run, clear };
}
