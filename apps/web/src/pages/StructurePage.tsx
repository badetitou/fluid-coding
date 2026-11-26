import { lazy, Suspense, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { CellInspector } from '../components/CellInspector';
import { EmptyState } from '../components/EmptyState';
import { PageHeader } from '../components/PageHeader';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { StructureMap } from '../components/StructureMap';
import { StructureTable } from '../components/StructureTable';
import { matrixStats } from '../lib/structure';
import type { Cell } from '../mock/data';

// Lazy: the analysis panel and its schema stay out of the initial 150 KiB budget.
const AnalysisSection = lazy(() => import('../components/AnalysisSection'));

type Lens = 'matrix' | 'table';

export function StructurePage() {
  const navigate = useNavigate();
  const ws = useWorkspace();
  const stats = matrixStats(ws);
  const initialCell = ws.cells.find((cell) => cell.changed) ?? ws.cells[0];
  const [lens, setLens] = useState<Lens>('matrix');
  const [activeId, setActiveId] = useState(initialCell?.id ?? '');
  const activeCell =
    ws.cells.find((cell) => cell.id === activeId) ?? initialCell;

  const activate = (cell: Cell) => {
    setActiveId((current) => (current === cell.id ? current : cell.id));
  };
  const openCell = () => {
    navigate('/code');
  };

  return (
    <div className="page">
      <PageHeader
        eyebrow="structure · layer × domain"
        title="The shape of the change"
        actions={
          <div className="segmented" role="group" aria-label="Matrix lens">
            <button
              type="button"
              aria-pressed={lens === 'matrix'}
              onClick={() => setLens('matrix')}
            >
              Matrix
            </button>
            <button
              type="button"
              aria-pressed={lens === 'table'}
              onClick={() => setLens('table')}
            >
              Table
            </button>
          </div>
        }
      />

      <div className="structure-layout">
        <Panel
          className="matrix-panel"
          title="Structure matrix"
          subtitle={`${stats.cells} cells · ${stats.symbols} symbols · ${stats.edges} edges`}
          actions={
            <div className="matrix-actions">
              <Pill tone="danger" dot>
                {stats.changed} changed
              </Pill>
              <Pill tone="warn" dot>
                {stats.impacted} impacted
              </Pill>
            </div>
          }
          flush
        >
          <div className="matrix-toolbar">
            <div className="legend" aria-label="Structure map legend">
              <span>
                <i className="legend-swatch is-changed" />changed
              </span>
              <span>
                <i className="legend-swatch is-impacted" />impacted d1
              </span>
              <span>
                <i className="legend-swatch is-impacted-2" />impacted d2
              </span>
              <span>
                <i className="legend-swatch is-stable" />stable
              </span>
              <span className="legend-note">size = symbols</span>
            </div>
          </div>
          {lens === 'matrix' ? (
            <StructureMap
              variant="full"
              activeId={activeCell?.id}
              onActivate={activate}
              onOpen={openCell}
            />
          ) : (
            <StructureTable
              cells={ws.cells}
              activeId={activeCell?.id}
              onActivate={activate}
              onOpen={openCell}
            />
          )}
          <div className="matrix-foot">
            <span>generation {ws.generation}</span>
            <span>click a cell to open /code</span>
          </div>
        </Panel>

        {activeCell ? (
          <CellInspector cell={activeCell} />
        ) : (
          <EmptyState title="No cell selected" detail="The matrix fixture is empty." />
        )}
      </div>

      <Suspense fallback={null}>
        <AnalysisSection />
      </Suspense>
    </div>
  );
}
