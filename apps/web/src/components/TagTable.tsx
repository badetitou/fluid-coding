import type { TagView } from '../lib/tags';
import { tagChips } from '../lib/tags';
import { formatPercent } from '../lib/format';
import type { PillTone } from './Pill';
import { Pill } from './Pill';

const statusTone: Record<TagView['status'], PillTone> = {
  accepted: 'good',
  proposed: 'warn',
  orphaned: 'danger',
  rejected: 'muted',
};

const provenanceTone: Record<TagView['provenance'], PillTone> = {
  human: 'accent',
  agent: 'violet',
  rule: 'muted',
  import: 'muted',
};

interface TagTableProps {
  rows: TagView[];
  onAccept: (id: string) => void;
  onReject: (id: string) => void;
  onRestore: (id: string) => void;
}

export function TagTable({ rows, onAccept, onReject, onRestore }: TagTableProps) {
  return (
    <ul className="tag-table">
      {rows.map((row) => (
        <li
          key={row.id}
          className="tag-row"
          data-status={row.status}
          data-provenance={row.provenance}
        >
          <div className="tag-main">
            <div className="tag-title">
              <span className="tag-kind">{row.kind}</span>
              <span className="tag-target">{row.target}</span>
              <Pill tone={statusTone[row.status]}>{row.status}</Pill>
              {row.decided ? <Pill tone="muted">local</Pill> : null}
            </div>
            <code className="tag-file">{row.file}</code>
            <div className="tag-chips">
              {tagChips(row).map((chip) => (
                <span key={`${chip.key}:${chip.value}`} className="chip">
                  <span>{chip.key}</span>
                  {chip.value}
                </span>
              ))}
            </div>
            {row.note ? <p className="tag-note">{row.note}</p> : null}
          </div>

          <div className="tag-meta">
            <div className="tag-meta-row">
              <Pill tone={provenanceTone[row.provenance]} dot>
                {row.provenance}
              </Pill>
              {row.status === 'orphaned' ? (
                <span className="tag-hint" title="The stable key no longer resolves after a refactor">
                  needs re-key
                </span>
              ) : null}
            </div>
            {row.confidence !== undefined ? (
              <div className="confidence">
                <meter
                  min={0}
                  max={1}
                  value={row.confidence}
                  low={0.6}
                  high={0.85}
                  optimum={1}
                  aria-label={`Proposal confidence ${formatPercent(row.confidence)}`}
                />
                <span>{formatPercent(row.confidence)}</span>
              </div>
            ) : null}
            <div className="tag-actions">
              {row.status === 'proposed' ? (
                <>
                  <button
                    type="button"
                    className="btn btn-small btn-accept"
                    onClick={() => onAccept(row.id)}
                  >
                    Accept
                  </button>
                  <button
                    type="button"
                    className="btn btn-small"
                    onClick={() => onReject(row.id)}
                  >
                    Reject
                  </button>
                </>
              ) : null}
              {row.status === 'rejected' ? (
                <button
                  type="button"
                  className="btn btn-small"
                  onClick={() => onRestore(row.id)}
                >
                  Restore
                </button>
              ) : null}
            </div>
          </div>
        </li>
      ))}
    </ul>
  );
}
