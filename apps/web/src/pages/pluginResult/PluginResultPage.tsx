import { Button } from '@/components/ui/button';
import { useRef } from 'react';
import type { ReviewTabEntry } from '@fluid-coding/contracts';
import { EmptyState } from '../../components/EmptyState';
import { Pill, type PillTone } from '../../components/Pill';
import { ViewShell } from '../../components/view/ViewShell';
import { OnDemandPage } from './OnDemandPage';
import { PluginResultStatus } from './PluginResultStatus';
import { ResultBody } from './ResultBody';
import { targetOf } from './model';
import { BODY, DISABLED } from './styles';
import { usePluginResult } from './usePluginResult';

const TONES: Record<string, PillTone> = { ready: 'good', indexing: 'warn', failed: 'danger', unsupported: 'muted' };

/** Lazy `plugin-result` review tab, in its own chunk: draws one result of a plugin Analysis. */
function ResultPage({ tab }: { tab: ReviewTabEntry }) {
  const target = targetOf(tab);
  const [resource, reload] = usePluginResult(target);
  // The body is never remounted, so it can take focus when the button that was focused goes away.
  const body = useRef<HTMLDivElement>(null);
  const state = resource.phase === 'error' || resource.phase === 'loading' ? null : resource.phase;
  const loading = resource.phase === 'loading';
  if (!target) {
    return (
      <ViewShell className="max-w-none">
        <EmptyState role="alert" title={`${tab.title} is not available`} detail="This view is not bound to an analysis result." />
      </ViewShell>
    );
  }
  // "Run again" stays a focusable button while loading (aria-disabled and a guard, not `disabled`).
  const runAgain = () => {
    if (!loading) reload();
  };
  // "Try again" lives in the status that the reload replaces: hand its focus to the body.
  const retry = () => {
    reload();
    body.current?.focus({ preventScroll: true });
  };
  return (
    <ViewShell
      className="max-w-none"
      busy={loading || resource.phase === 'indexing'}
      actions={
        <>
          {state ? <Pill tone={TONES[state] ?? 'neutral'} dot>{state}</Pill> : null}
          <Button type="button" variant="outline" size="xs" onClick={runAgain} aria-disabled={loading} className={DISABLED}>
            Run again
          </Button>
        </>
      }
    >
      <div className={BODY} ref={body} tabIndex={-1} role="region" aria-label="Result">
        {resource.phase === 'ready' ? <ResultBody data={resource.data.data} /> : <PluginResultStatus resource={resource} onRetry={retry} />}
      </div>
    </ViewShell>
  );
}

/** An analysis that runs only when asked (#319) has its own page; every other result loads at once. */
function PluginResultPage({ tab }: { tab: ReviewTabEntry }) {
  const target = targetOf(tab);
  return tab.onDemand && target ? <OnDemandPage tab={tab} target={target} /> : <ResultPage tab={tab} />;
}

export default PluginResultPage;
