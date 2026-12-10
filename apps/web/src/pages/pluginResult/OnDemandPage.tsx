import '../../styles/plugin-result.css';
import type { ReviewTabEntry } from '@fluid-coding/contracts';
import { EmptyState } from '../../components/EmptyState';
import { Pill } from '../../components/Pill';
import { ViewShell } from '../../components/view/ViewShell';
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
    <ViewShell
      className="plugin-result-page"
      busy={busy}
      actions={
        <>
          <Pill tone={tone} dot>{view.phase}</Pill>
          {view.phase === 'ready' ? (
            <button type="button" className="btn btn-small" onClick={run}>Run again</button>
          ) : null}
        </>
      }
    >
      <div className="pr-body" tabIndex={-1} role="region" aria-label="Result">
        {view.phase === 'ready' ? (
          <ResultBody data={view.data} />
        ) : view.phase === 'unsupported' ? (
          <EmptyState role="status" title="This analysis does not support the project" detail={view.message} />
        ) : (
          <OnDemandStatus view={view} onRun={run} onCancel={cancel} />
        )}
      </div>
    </ViewShell>
  );
}
