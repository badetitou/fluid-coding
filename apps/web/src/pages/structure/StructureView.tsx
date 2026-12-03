import { useState } from 'react';
import type { StructureMatrix } from '@fluid-coding/contracts';
import { CellInspector } from '../../components/CellInspector';
import { Panel } from '../../components/Panel';
import { Pill } from '../../components/Pill';
import { StructureMap } from '../../components/StructureMap';
import { StructureTable } from '../../components/StructureTable';

type Lens = 'matrix' | 'table';

/** The loaded matrix: the grid or table lens, and the inspector of the selected cell. */
export function StructureView({ matrix }: { matrix: StructureMatrix }) {
  const [lens, setLens] = useState<Lens>('matrix');
  const [activeIndex, setActiveIndex] = useState(0);
  const { cells, edges, stats } = matrix;

  return (
    <div className="structure-layout">
      <Panel
        className="matrix-panel"
        title="Structure matrix"
        subtitle={`${cells.length} cells · ${stats.symbols} symbols · ${stats.edges} edges`}
        actions={
          <div className="matrix-actions">
            <Pill tone="accent" dot>
              {edges.length} edge groups
            </Pill>
          </div>
        }
        flush
      >
        <div className="matrix-toolbar">
          <div className="segmented" role="group" aria-label="Matrix lens">
            <button type="button" aria-pressed={lens === 'matrix'} onClick={() => setLens('matrix')}>
              Matrix
            </button>
            <button type="button" aria-pressed={lens === 'table'} onClick={() => setLens('table')}>
              Table
            </button>
          </div>
          <div className="legend" aria-label="Structure map legend">
            <span className="legend-note">size = symbols</span>
          </div>
        </div>
        {lens === 'matrix' ? (
          <StructureMap matrix={matrix} activeIndex={activeIndex} onActivate={setActiveIndex} />
        ) : (
          <StructureTable matrix={matrix} activeIndex={activeIndex} onActivate={setActiveIndex} />
        )}
        <div className="matrix-foot">
          <span>{matrix.warnings?.join(' · ') ?? 'Select a cell to inspect it'}</span>
        </div>
      </Panel>
      <CellInspector matrix={matrix} index={activeIndex} />
    </div>
  );
}
