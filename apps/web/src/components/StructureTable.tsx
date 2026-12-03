import type { StructureMatrix } from '@fluid-coding/contracts';
import { cellDegrees } from '../pages/structure/model';

interface StructureTableProps {
  matrix: StructureMatrix;
  activeIndex?: number;
  onActivate: (index: number) => void;
}

export function StructureTable({ matrix, activeIndex, onActivate }: StructureTableProps) {
  const degrees = cellDegrees(matrix);
  return (
    <div className="table-scroll">
      <table className="data-table structure-table">
        <caption className="sr-only">Structure cells, their symbols, files and edges</caption>
        <thead>
          <tr>
            <th scope="col">Layer</th>
            <th scope="col">Domain</th>
            <th scope="col" className="num">
              Symbols
            </th>
            <th scope="col" className="num">
              Files
            </th>
            <th scope="col" className="num">
              Edges
            </th>
          </tr>
        </thead>
        <tbody>
          {matrix.cells.map((cell, index) => (
            <tr
              key={cell.id}
              data-active={activeIndex === index ? 'true' : 'false'}
              aria-current={activeIndex === index ? 'true' : undefined}
              onMouseEnter={() => onActivate(index)}
            >
              <td>
                <button
                  type="button"
                  className="cell-select"
                  onClick={() => onActivate(index)}
                  onFocus={() => onActivate(index)}
                >
                  <code>{cell.layer}</code>
                </button>
              </td>
              <td>
                <code>{cell.domain}</code>
              </td>
              <td className="num">{cell.symbols}</td>
              <td className="num">{cell.files ?? '—'}</td>
              <td className="num">{degrees[index] ?? 0}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
