import { Fragment } from 'react';
import type { StructureMatrix } from '@fluid-coding/contracts';
import { cellLabel, layerSymbols, matrixGrid } from '../pages/structure/model';

interface StructureMapProps {
  matrix: StructureMatrix;
  activeIndex?: number;
  onActivate: (index: number) => void;
}

/** The layer × domain grid. Cell size is its symbol count; the cell index is the server's. */
export function StructureMap({ matrix, activeIndex, onActivate }: StructureMapProps) {
  const grid = matrixGrid(matrix);
  return (
    <div className="matrix-scroll">
      <div
        className="matrix"
        style={{ gridTemplateColumns: `110px repeat(${grid.domains.length}, minmax(74px, 1fr))` }}
        role="group" aria-label="Structure matrix, layers by domains">
        <div className="matrix-corner" aria-hidden="true" />
        {grid.domains.map((domain) => (
          <div key={domain} className="matrix-domain">
            {domain}
          </div>
        ))}
        {grid.layers.map((layer) => (
          <Fragment key={layer.id}>
            <div className="matrix-layer">
              <span>{layer.label}</span>
              <small>{layerSymbols(matrix, layer.id)} sym</small>
            </div>
            {grid.domains.map((domain) => {
              const index = grid.indexAt(layer.id, domain);
              if (index === undefined) {
                return <div key={`empty:${layer.id}:${domain}`} className="cell cell-empty" aria-hidden="true" />;
              }
              const cell = matrix.cells[index]!;
              return (
                <button
                  key={cell.id}
                  type="button"
                  className="cell"
                  data-size={Math.min(cell.symbols, 4)}
                  data-active={activeIndex === index ? 'true' : 'false'}
                  aria-pressed={activeIndex === index}
                  aria-label={`${cellLabel(cell)}: ${cell.symbols} symbols`}
                  onMouseEnter={() => onActivate(index)}
                  onFocus={() => onActivate(index)}
                  onClick={() => onActivate(index)}
                >
                  <span className="cell-size">{cell.symbols}</span>
                  <span className="cell-bars" aria-hidden="true">
                    {Array.from({ length: Math.min(cell.symbols, 4) }, (_, bar) => (
                      <i key={bar} />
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
