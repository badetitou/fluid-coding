import '../../styles/structure.css';
import type { CSSProperties } from 'react';
import { Pill } from '../../components/Pill';
import { useNarrow } from '../../components/useNarrow';
import { VirtualList } from '../structure/VirtualList';
import type { AnnotationsDisplay } from './shapes';

const ROW = 44;
/** Narrow: the label, the place and the tags each get a line. */
const ROW_NARROW = 84;
const VISIBLE = 10;

/** The `annotations` shape: chips and folds by file and line. Rows are virtualised; the source is on hover. */
export function AnnotationsView({ display }: { display: AnnotationsDisplay }) {
  const row = useNarrow() ? ROW_NARROW : ROW;
  if (display.empty) {
    return <p className="pr-note">Annotations: {display.empty}.</p>;
  }
  const style = { '--pr-h': `${Math.min(display.rows.length, VISIBLE) * row + 2}px` } as CSSProperties;
  return (
    <div className="pr-rows" style={style}>
      <p className="pr-note">Scope: {display.scope}.</p>
      <VirtualList
        items={display.rows}
        rowHeight={row}
        label={`${display.rows.length} annotations`}
        renderRow={(item) => (
          <div className="pr-annotation" title={`${item.source}${item.detail ? `: ${item.detail}` : ''}`}>
            <span className="pr-value">{item.label}</span>
            <span className="pr-where">
              <span className="pr-key" title={item.path}>{item.path}</span>
              <span className="pr-meta">{item.where}</span>
            </span>
            <span className="pr-tags">
              <Pill tone={item.kind === 'fold' ? 'violet' : 'neutral'}>
                {item.kind === 'fold' ? `fold${item.foldReason ? `: ${item.foldReason}` : ''}${item.open ? ' (shown open)' : ''}` : 'chip'}
              </Pill>
              {item.approximate ? <Pill tone="warn">approximate</Pill> : null}
              <Pill tone={item.confidence === 'exact' ? 'good' : 'muted'}>{item.confidence}</Pill>
            </span>
          </div>
        )}
      />
      {display.note ? <p className="pr-note">{display.note}</p> : null}
    </div>
  );
}
