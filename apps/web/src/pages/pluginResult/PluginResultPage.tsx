import '../../styles/plugin-result.css';
import type { ReviewTabEntry } from '@fluid-coding/contracts';
import { EmptyState } from '../../components/EmptyState';
import { Pill, type PillTone } from '../../components/Pill';
import { PluginResultStatus } from './PluginResultStatus';
import { ResultBody } from './ResultBody';
import { targetOf } from './model';
import { usePluginResult } from './usePluginResult';

const TONES: Record<string, PillTone> = { ready: 'good', indexing: 'warn', failed: 'danger', unsupported: 'muted' };

/** Lazy `plugin-result` review tab, in its own chunk: draws one result of a plugin Analysis. */
function PluginResultPage({ tab }: { tab: ReviewTabEntry }) {
  const target = targetOf(tab);
  const [resource, reload] = usePluginResult(target);
  const state = resource.phase === 'error' || resource.phase === 'loading' ? null : resource.phase;
  if (!target) {
    return (
      <section className="page plugin-result-page">
        <EmptyState role="alert" title={`${tab.title} is not available`} detail="This view is not bound to an analysis result." />
      </section>
    );
  }
  return (
    <section className="page plugin-result-page" aria-busy={resource.phase === 'loading' || resource.phase === 'indexing'}>
      <header className="pr-head">
        <div className="pr-heading">
          <h2 className="pr-title">{tab.title}</h2>
          <ul className="structure-facts" aria-label="Analysis details">
            <li><Pill tone="accent" title="The plugin analysis result this tab reads">{target.analysis}.{target.result}</Pill></li>
            {state ? <li><Pill tone={TONES[state] ?? 'neutral'} dot>{state}</Pill></li> : null}
          </ul>
        </div>
        <button type="button" className="btn btn-small" onClick={reload} disabled={resource.phase === 'loading'}>
          Run again
        </button>
      </header>
      <div className="pr-body" key={resource.phase}>
        {resource.phase === 'ready' ? <ResultBody data={resource.data.data} /> : <PluginResultStatus resource={resource} onRetry={reload} />}
      </div>
    </section>
  );
}

export default PluginResultPage;
