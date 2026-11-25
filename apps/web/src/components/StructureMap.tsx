import { Fragment } from 'react';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import type { Cell } from '../mock/data';
import { cellState, layerSize, stateLabel } from '../lib/structure';

interface StructureMapProps {
  variant?: 'mini' | 'full';
  activeId?: string;
  onActivate?: (cell: Cell) => void;
  onOpen?: (cell: Cell) => void;
}

export function StructureMap({
  variant = 'mini',
  activeId,
  onActivate,
  onOpen,
}: StructureMapProps) {
  const ws = useWorkspace();
  const { cells, domains, layers } = ws;
  if (variant === 'mini') {
    return (
      <div
        className="structure-mini"
        role="img"
        aria-label="Structure map: changed and impacted cells across layers and domains"
      >
        {cells.map((cell) => {
          const state = cellState(cell);
          return (
            <div
              key={cell.id}
              className="mini-cell"
              data-state={state}
              data-size={Math.min(cell.size, 4)}
              title={`${cell.layer} / ${cell.domain} · ${cell.size} symbols · ${stateLabel(state)}`}
            />
          );
        })}
      </div>
    );
  }

  return (
    <div className="matrix-scroll">
      <div className="matrix" role="group" aria-label="Structure matrix, layers by domains">
        <div className="matrix-corner" aria-hidden="true" />
        {domains.map((domain) => (
          <div key={domain} className="matrix-domain">
            {domain}
          </div>
        ))}
        {layers.map((layer) => (
          <Fragment key={layer.id}>
            <div className="matrix-layer">
              <span>{layer.label}</span>
              <small>{layerSize(ws, layer.id)} sym</small>
            </div>
            {domains.map((domain) => {
              const cell = cells.find(
                (candidate) => candidate.layer === layer.id && candidate.domain === domain,
              );
              if (!cell) {
                return (
                  <div
                    key={`empty:${layer.id}:${domain}`}
                    className="cell cell-empty"
                    aria-hidden="true"
                  />
                );
              }
              const state = cellState(cell);
              return (
                <button
                  key={cell.id}
                  type="button"
                  className="cell"
                  data-state={state}
                  data-size={Math.min(cell.size, 4)}
                  data-active={activeId === cell.id ? 'true' : 'false'}
                  aria-pressed={activeId === cell.id}
                  aria-label={`${layer.label} / ${domain}: ${cell.size} symbols, ${stateLabel(state)}`}
                  onMouseEnter={() => onActivate?.(cell)}
                  onFocus={() => onActivate?.(cell)}
                  onClick={() => onOpen?.(cell)}
                >
                  <span className="cell-size">{cell.size}</span>
                  <span className="cell-state">
                    {state === 'stable' ? '' : stateLabel(state)}
                  </span>
                  <span className="cell-bars" aria-hidden="true">
                    {Array.from({ length: Math.min(cell.size, 4) }, (_, index) => (
                      <i key={index} />
                    ))}
                  </span>
                </button>
              );
            })}
          </Fragment>
        ))}
      </div>
    </div>
  );
}
