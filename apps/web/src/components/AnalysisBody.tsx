import type { ModelAnalysisResponse } from '@fluid-coding/contracts';
import {
  NAME_RESOLVED_NOTE,
  analysisSummary,
  baselineLabel,
  cycleViews,
  deltaViews,
  entityLabel,
  selfCallViews,
  topDegrees,
  unusedByFile,
} from '../lib/modelAnalysis';
import { Pill } from './Pill';

const DEGREE_LIMIT = 15;
const UNUSED_FILE_LIMIT = 12;

export function AnalysisBody({ analysis }: { analysis: ModelAnalysisResponse }) {
  const summary = analysisSummary(analysis);
  const deltas = deltaViews(analysis.delta);
  const cycles = cycleViews(analysis);
  const selfCalls = selfCallViews(analysis);
  const degrees = topDegrees(analysis.degrees, DEGREE_LIMIT);
  const unused = unusedByFile(analysis.unused).slice(0, UNUSED_FILE_LIMIT);

  return (
    <div className="analysis-grid">
      <section className="analysis-delta" aria-label="Analysis delta">
        <h3>
          Delta <Pill tone="muted" mono={false}>{baselineLabel(analysis.baseline)}</Pill>
        </h3>
        {deltas.length === 0 ? (
          <p className="muted">
            {analysis.baseline.note ?? 'The baseline could not be inspected; no delta is shown.'}
          </p>
        ) : (
          <div className="analysis-delta-values">
            {deltas.map((row) => (
              <Pill key={row.label} tone={row.tone} title={row.risk ? `change in ${row.label}` : row.label}>
                {row.value} {row.label}
              </Pill>
            ))}
          </div>
        )}
        <p className="muted">current − baseline · signed counts from the Model engine.</p>
      </section>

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
