import '../../styles/structure.css';
import type { CSSProperties } from 'react';
import { Pill } from '../../components/Pill';
import { VirtualList } from '../structure/VirtualList';
import type { AnnotationsDisplay } from './shapes';

const ROW = 40;
const VISIBLE = 10;

/** The `annotations` shape: chips and folds by file and line. Rows are virtualised; the source is on hover. */
export function AnnotationsView({ display }: { display: AnnotationsDisplay }) {
  if (display.empty) {
    return <p className="pr-note">Annotations: {display.empty}.</p>;
  }
  const style = { '--pr-h': `${Math.min(display.rows.length, VISIBLE) * ROW + 2}px` } as CSSProperties;
  return (
    <div className="pr-rows" style={style}>
      <p className="pr-note">Scope: {display.scope}.</p>
      <VirtualList
        items={display.rows}
        rowHeight={ROW}
        label={`${display.rows.length} annotations`}
        renderRow={(row) => (
          <div className="pr-annotation" title={`${row.source}${row.detail ? `: ${row.detail}` : ''}`}>
            <span className="pr-key">{row.path}</span>
            <span className="pr-meta">{row.where}</span>
            <span className="pr-value">{row.label}</span>
            <span className="pr-tags">
              <Pill tone={row.kind === 'fold' ? 'violet' : 'neutral'}>
                {row.kind === 'fold' ? `fold${row.foldReason ? `: ${row.foldReason}` : ''}${row.open ? ' (shown open)' : ''}` : 'chip'}
              </Pill>
              {row.approximate ? <Pill tone="warn">approximate</Pill> : null}
              <Pill tone={row.confidence === 'exact' ? 'good' : 'muted'}>{row.confidence}</Pill>
            </span>
          </div>
        )}
      />
      {display.note ? <p className="pr-note">{display.note}</p> : null}
    </div>
  );
}
