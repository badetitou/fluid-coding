import type { Anno } from './model';

/**
 * Chips whose anchor is not on a line this diff shows. They have no row to sit on, so the file header
 * lists them, each with its line and side. Native `<details>`: Enter and Space toggle it.
 */
export function DiffOutsideChips({ chips }: { chips: readonly Anno[] }) {
  if (chips.length === 0) return null;
  return (
    <details className="diff-outside">
      <summary>
        {chips.length} chip{chips.length === 1 ? '' : 's'} outside the changed lines
      </summary>
      <ul aria-label="Chips outside the changed lines">
        {chips.map((chip) => (
          <li key={chip.id} title={chip.detail}>
            <span className="diff-outside-where">
              line {chip.line}
              {chip.side === 'old' ? ' (before)' : ''}
            </span>
            <span>{chip.label}</span>
            {chip.approximate ? <span className="diff-outside-where">approximate</span> : null}
            {chip.detail ? <span className="diff-detail-text">{chip.detail}</span> : null}
          </li>
        ))}
      </ul>
    </details>
  );
}
