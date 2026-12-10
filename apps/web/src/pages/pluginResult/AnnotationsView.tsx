import '../../styles/structure.css';
import type { CSSProperties } from 'react';
import { Pill } from '../../components/Pill';
import { useNarrow } from '../../components/useNarrow';
import { VirtualList } from '../structure/VirtualList';
import type { AnnotationsDisplay } from './shapes';
import { NOTE, VROWS } from './styles';

const ROW = 44;
/** Narrow: the label, the place and the tags each get a line. */
const ROW_NARROW = 84;
const VISIBLE = 10;

/** The `annotations` shape: chips and folds by file and line. Rows are virtualised; the source is on hover. */
export function AnnotationsView({ display }: { display: AnnotationsDisplay }) {
  const row = useNarrow() ? ROW_NARROW : ROW;
  if (display.empty) {
    return <p className={NOTE}>Annotations: {display.empty}.</p>;
  }
  const style = { '--pr-h': `${Math.min(display.rows.length, VISIBLE) * row + 2}px` } as CSSProperties;
  return (
    <div className="flex min-w-0 flex-col gap-2.5" style={style}>
      <p className={NOTE}>Scope: {display.scope}.</p>
      <VirtualList
        className={VROWS}
        items={display.rows}
        rowHeight={row}
        label={`${display.rows.length} annotations`}
        renderRow={(item) => (
          <div className="grid min-w-0 flex-auto grid-cols-1 content-center items-center gap-x-2.5 gap-y-0.5 overflow-hidden min-[721px]:grid-cols-[minmax(0,1.2fr)_minmax(0,1.6fr)_auto] min-[721px]:content-normal min-[721px]:gap-y-1" title={`${item.source}${item.detail ? `: ${item.detail}` : ''}`}>
            <span className="min-w-0 truncate font-semibold text-foreground">{item.label}</span>
            <span className="flex min-w-0 gap-2 truncate">
              <span className="min-w-0 truncate font-medium text-(--ink-2)" title={item.path}>{item.path}</span>
              <span className="shrink-0 text-muted-foreground">{item.where}</span>
            </span>
            <span className="flex flex-none flex-wrap gap-1 min-[721px]:flex-nowrap">
              <Pill tone={item.kind === 'fold' ? 'violet' : 'neutral'}>
                {item.kind === 'fold' ? `fold${item.foldReason ? `: ${item.foldReason}` : ''}${item.open ? ' (shown open)' : ''}` : 'chip'}
              </Pill>
              {item.approximate ? <Pill tone="warn">approximate</Pill> : null}
              <Pill tone={item.confidence === 'exact' ? 'good' : 'muted'}>{item.confidence}</Pill>
            </span>
          </div>
        )}
      />
      {display.note ? <p className={NOTE}>{display.note}</p> : null}
    </div>
  );
}
