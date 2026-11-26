import type { ModelAnalysis } from '@fluid-coding/contracts';
import {
  NAME_RESOLVED_NOTE,
  analysisSummary,
  cycleViews,
  entityLabel,
  selfCallViews,
  topDegrees,
  unusedByFile,
} from '../lib/modelAnalysis';
import { Pill } from './Pill';

const DEGREE_LIMIT = 15;
const UNUSED_FILE_LIMIT = 12;

export function AnalysisBody({ analysis }: { analysis: ModelAnalysis }) {
  const summary = analysisSummary(analysis);
  const cycles = cycleViews(analysis);
  const selfCalls = selfCallViews(analysis);
  const degrees = topDegrees(analysis.degrees, DEGREE_LIMIT);
  const unused = unusedByFile(analysis.unused).slice(0, UNUSED_FILE_LIMIT);

  return (
    <div className="analysis-grid">
      <section aria-label="Cycles">
        <h3>
          Cycles <Pill tone={summary.cycles > 0 ? 'danger' : 'muted'}>{summary.cycles}</Pill>
        </h3>
        {cycles.length === 0 ? (
          <p className="muted">No Calls/References cycle in the indexed graph.</p>
        ) : (
          <ul className="analysis-list">
            {cycles.map((cycle) => (
              <li key={cycle.id}>
                <strong>{cycle.size} entities</strong>
                <ul>
                  {cycle.members.map((member) => (
                    <li key={member.key}>
                      <span className="symbol-name">{member.label}</span>
                      <code className="symbol-file">{member.file}</code>
                    </li>
                  ))}
                </ul>
              </li>
            ))}
          </ul>
        )}
        {selfCalls.length > 0 ? (
          <details className="analysis-recursion">
            <summary>Recursion ({summary.selfCalls})</summary>
            <ul className="analysis-list">
              {selfCalls.map((call) => (
                <li key={call.key}>
                  <span className="symbol-name">{call.label}</span>
                  <code className="symbol-file">{call.file}</code>
                </li>
              ))}
            </ul>
          </details>
        ) : null}
        <p className="muted">{NAME_RESOLVED_NOTE}</p>
      </section>

      <section aria-label="Degree ranking">
        <h3>Most connected</h3>
        <ol className="analysis-list">
          {degrees.map((row) => (
            <li key={row.key}>
              <span className="symbol-kind">{row.kind}</span>
              <span className="symbol-name">{entityLabel(row.key)}</span>
              <span className="relation-weight" title="incoming + outgoing">
                {row.incoming} in · {row.outgoing} out
              </span>
            </li>
          ))}
        </ol>
        {degrees.length === 0 ? <p className="muted">No relation between indexed entities.</p> : null}
      </section>

      <section aria-label="Isolated entities">
        <h3>
          Isolated <Pill tone="muted">{summary.unused}</Pill>
        </h3>
        {unused.map((group) => (
          <div key={group.file} className="analysis-file">
            <code className="symbol-file">{group.file}</code>
            <span>{group.rows.map((row) => row.name).join(', ')}</span>
          </div>
        ))}
        {summary.unused > summary.unusedShown ? (
          <p className="muted">{summary.unused - summary.unusedShown} more not listed.</p>
        ) : null}
        <p className="muted">No incoming or outgoing relation: a lead for dead code, not proof.</p>
        {summary.unused === 0 ? <p className="muted">Every source entity has at least one relation.</p> : null}
      </section>
    </div>
  );
}
