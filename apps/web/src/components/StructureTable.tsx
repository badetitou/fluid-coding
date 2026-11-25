import type { Cell } from '../mock/data';
import { cellState, stateLabel } from '../lib/structure';
import type { PillTone } from './Pill';
import { Pill } from './Pill';

const stateTone: Record<ReturnType<typeof cellState>, PillTone> = {
  changed: 'danger',
  'impacted-1': 'warn',
  'impacted-2': 'accent',
  stable: 'muted',
};

interface StructureTableProps {
  cells: Cell[];
  activeId?: string;
  onActivate: (cell: Cell) => void;
  onOpen: (cell: Cell) => void;
}

export function StructureTable({ cells, activeId, onActivate, onOpen }: StructureTableProps) {
  return (
    <div className="table-scroll">
      <table className="data-table structure-table">
        <caption className="sr-only">Structure cells, their size and impact distance</caption>
        <thead>
          <tr>
            <th scope="col">Layer</th>
            <th scope="col">Domain</th>
            <th scope="col" className="num">
              Symbols
            </th>
            <th scope="col">State</th>
            <th scope="col">Impact</th>
            <th scope="col">
              <span className="sr-only">Open</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {cells.map((cell) => {
            const state = cellState(cell);
            return (
              <tr
                key={cell.id}
                data-active={activeId === cell.id ? 'true' : 'false'}
                onMouseEnter={() => onActivate(cell)}
                onFocus={() => onActivate(cell)}
              >
                <td>
                  <code>{cell.layer}</code>
                </td>
                <td>
                  <code>{cell.domain}</code>
                </td>
                <td className="num">{cell.size}</td>
                <td>
                  <Pill tone={stateTone[state]}>{stateLabel(state)}</Pill>
                </td>
                <td>{cell.distance === undefined ? '—' : `d${cell.distance}`}</td>
                <td className="row-action">
                  <button type="button" className="btn btn-small" onClick={() => onOpen(cell)}>
                    Open code
                  </button>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
