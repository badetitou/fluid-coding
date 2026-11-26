import { useState } from 'react';
import { useModelAnalysis } from '../hooks/useModelAnalysis';
import { analysisSummary, baselineLabel, summaryLine } from '../lib/modelAnalysis';
import { AnalysisBody } from './AnalysisBody';
import { EmptyState } from './EmptyState';
import { Panel } from './Panel';

/** Lazy-loaded by the Structure page. Collapsed by default: the analysis is fetched from the server the first time it is opened. */
export default function AnalysisSection() {
  const [open, setOpen] = useState(false);
  const state = useModelAnalysis(open);
  const subtitle =
    state.status === 'ready'
      ? `${summaryLine(analysisSummary(state.analysis))} · ${baselineLabel(state.analysis.baseline)}`
      : 'cycles · isolated entities · degree ranking · signed delta';

  return (
    <Panel
      className="analysis-panel"
      title="Analysis"
      subtitle={subtitle}
      actions={
        <button
          type="button"
          className="btn"
          aria-expanded={open}
          onClick={() => setOpen((value) => !value)}
        >
          {open ? 'Hide' : 'Show'}
        </button>
      }
    >
      {!open ? (
        <p className="muted">Computed by the Model engine on the server when opened.</p>
      ) : state.status === 'ready' ? (
        <AnalysisBody analysis={state.analysis} />
      ) : state.status === 'error' ? (
        <EmptyState title="Analysis unavailable" detail={state.message} />
      ) : (
        <p className="muted" role="status">
          Loading analysis…
        </p>
      )}
    </Panel>
  );
}
