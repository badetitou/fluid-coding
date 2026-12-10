import { useMemo, useState, type KeyboardEvent } from 'react';
import { EmptyState } from '../../components/EmptyState';
import { ViewShell } from '../../components/view/ViewShell';
import { CellInspector } from './CellInspector';
import { MatrixGrid } from './MatrixGrid';
import { MatrixToolbar } from './MatrixToolbar';
import { buildGrid, domainGroup, escapeAction, impactSummary, joinImpact, slotImpact, type Filters, type Impact, type Matrix } from './model';

interface ViewProps {
  matrix: Matrix;
  /** Null while the impact answer is missing or not ready. */
  impact: Impact | null;
}

/** A ready matrix: filters, the windowed grid and the cell inspector. The overlay is a declared setting. */
export function MatrixView({ matrix, impact }: ViewProps) {
  const [filters, setFilters] = useState<Filters>({ text: '', language: null });
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());
  const [selected, setSelected] = useState<string | null>(null);
  const [overlay, setOverlay] = useState(true);
  const grid = useMemo(() => buildGrid(matrix, filters, expanded), [matrix, filters, expanded]);
  const marks = useMemo(() => joinImpact(impact), [impact]);
  const hasMarks = marks.size > 0;

  const toggleGroup = (group: string) =>
    setExpanded((current) => {
      const next = new Set(current);
      if (!next.delete(group)) next.add(group);
      return next;
    });
  const select = (cellId: string) => {
    const cell = matrix.cells.find((candidate) => candidate.id === cellId);
    if (cell) setExpanded((current) => new Set(current).add(domainGroup(cell.domain)));
    setSelected(cellId);
  };
  const orphans = grid.dropped > 0 ? `; ${grid.dropped} on layers the matrix does not list, not shown` : '';
  const shown = `${grid.visibleCells} of ${matrix.cells.length} cells, ${grid.columns.length} columns${orphans}`;
  const onEscape = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key !== 'Escape') return;
    const target = event.target as HTMLElement;
    const action = escapeAction(target.tagName, target instanceof HTMLInputElement ? target.value : '');
    if (action === 'clear') setFilters((current) => ({ ...current, text: '' }));
    else if (action === 'blur') target.blur();
    else setSelected(null);
  };

  return (
    <ViewShell
      className="structure-page"
      summary={impactSummary(impact)}
      toolbar={
        <MatrixToolbar
          filters={filters}
          languages={matrix.languages}
          onFilters={setFilters}
          onExpandAll={() => setExpanded(new Set(grid.groups.concat([...expanded])))}
          onCollapseAll={() => setExpanded(new Set())}
          summary={shown}
        />
      }
      settings={[
        {
          kind: 'toggle',
          id: 'impact-overlay',
          label: 'Impact overlay',
          checked: overlay && hasMarks,
          disabled: !hasMarks,
          reason: hasMarks ? undefined : 'Nothing changed to overlay',
          onChange: setOverlay,
        },
      ]}
    >
      <div className="structure" onKeyDown={onEscape}>
        {matrix.cells.length === 0 ? (
          <EmptyState title="The matrix is empty" detail="Structure placed no entity in a cell. Check the languages above for skipped entities." />
        ) : grid.columns.length === 0 ? (
          <EmptyState title="No domain matches" detail="Clear the filter or choose another language." />
        ) : (
          <div className="structure-body" data-inspector={selected ? 'open' : 'closed'}>
            <MatrixGrid grid={grid} marks={overlay && hasMarks ? marks : null} selected={selected} onSelect={select} onToggleGroup={toggleGroup} />
            {selected ? (
              <CellInspector
                key={selected}
                matrix={matrix}
                cellId={selected}
                mark={slotImpact([selected], marks)}
                onClose={() => setSelected(null)}
                onSelect={select}
              />
            ) : null}
          </div>
        )}
        <p className="structure-note">Arrow keys move between cells, Enter opens a cell or a group, G folds the group, Escape closes the inspector.</p>
      </div>
    </ViewShell>
  );
}
