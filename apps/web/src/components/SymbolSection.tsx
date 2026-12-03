import type { StructureCell } from '@fluid-coding/contracts';

/** Symbol counts of a cell. Symbol names are not in the matrix contract, so the list is not shown. */
export function SymbolSection({ cell }: { cell: StructureCell }) {
  return (
    <section className="inspector-section">
      <h3>Symbols</h3>
      <p className="muted">
        {cell.symbols} top-level {cell.symbols === 1 ? 'symbol' : 'symbols'}
        {cell.files !== undefined ? ` in ${cell.files} ${cell.files === 1 ? 'file' : 'files'}` : ''}. Symbol names
        are not served by the matrix yet.
      </p>
    </section>
  );
}
