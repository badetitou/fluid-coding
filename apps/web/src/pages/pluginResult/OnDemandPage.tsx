import '../../styles/plugin-result.css';
import type { ReviewTabEntry } from '@fluid-coding/contracts';
import { EmptyState } from '../../components/EmptyState';
import { Pill } from '../../components/Pill';
import { OnDemandStatus } from './OnDemandStatus';
import { ResultBody } from './ResultBody';
import type { Target } from './model';
import { useOnDemand } from './useOnDemand';

/**
 * The review tab of an analysis that runs only when the reviewer asks (#319): idle until "Run", then
 * running (stoppable), then the shared result body or a typed failure.
 */
export function OnDemandPage({ tab, target }: { tab: ReviewTabEntry; target: Target }) {
  const { view, run, cancel } = useOnDemand(target);
  const busy = view.phase === 'loading' || view.phase === 'running';
  const tone = view.phase === 'ready' ? 'good' : view.phase === 'failed' ? 'danger' : 'muted';
  return (
    <section className="page plugin-result-page" aria-busy={busy}>
      <header className="pr-head">
        <div className="pr-heading">
          <h2 className="pr-title">{tab.title}</h2>
          <ul className="structure-facts" aria-label="Analysis details">
            <li><Pill tone="accent" title="The analysis result this tab reads">{target.analysis}.{target.result}</Pill></li>
            <li><Pill tone={tone} dot>{view.phase}</Pill></li>
          </ul>
        </div>
        {view.phase === 'ready' ? (
          <button type="button" className="btn btn-small" onClick={run}>Run again</button>
        ) : null}
      </header>
      <div className="pr-body" tabIndex={-1} role="region" aria-label="Result">
        {view.phase === 'ready' ? (
          <ResultBody data={view.data} />
        ) : view.phase === 'unsupported' ? (
          <EmptyState role="status" title="This analysis does not support the project" detail={view.message} />
        ) : (
          <OnDemandStatus view={view} onRun={run} onCancel={cancel} />
        )}
      </div>
    </section>
  );
}
