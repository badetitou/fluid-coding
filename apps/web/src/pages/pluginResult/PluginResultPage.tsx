import '../../styles/plugin-result.css';
import { useRef } from 'react';
import type { ReviewTabEntry } from '@fluid-coding/contracts';
import { EmptyState } from '../../components/EmptyState';
import { Pill, type PillTone } from '../../components/Pill';
import { OnDemandPage } from './OnDemandPage';
import { PluginResultStatus } from './PluginResultStatus';
import { ResultBody } from './ResultBody';
import { targetOf } from './model';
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
      <section className="page plugin-result-page">
        <EmptyState role="alert" title={`${tab.title} is not available`} detail="This view is not bound to an analysis result." />
      </section>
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
    <section className="page plugin-result-page" aria-busy={loading || resource.phase === 'indexing'}>
      <header className="pr-head">
        <div className="pr-heading">
          <h2 className="pr-title">{tab.title}</h2>
          <ul className="structure-facts" aria-label="Analysis details">
            <li><Pill tone="accent" title="The plugin analysis result this tab reads">{target.analysis}.{target.result}</Pill></li>
            {state ? <li><Pill tone={TONES[state] ?? 'neutral'} dot>{state}</Pill></li> : null}
          </ul>
        </div>
        <button type="button" className="btn btn-small" onClick={runAgain} aria-disabled={loading}>
          Run again
        </button>
      </header>
      <div className="pr-body" ref={body} tabIndex={-1} role="region" aria-label="Result">
        {resource.phase === 'ready' ? <ResultBody data={resource.data.data} /> : <PluginResultStatus resource={resource} onRetry={retry} />}
      </div>
    </section>
  );
}

/** An analysis that runs only when asked (#319) has its own page; every other result loads at once. */
function PluginResultPage({ tab }: { tab: ReviewTabEntry }) {
  const target = targetOf(tab);
  return tab.onDemand && target ? <OnDemandPage tab={tab} target={target} /> : <ResultPage tab={tab} />;
}

export default PluginResultPage;
