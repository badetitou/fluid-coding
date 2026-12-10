import type { Anno } from './model';

/**
 * Chips whose anchor is not on a line this diff shows. They have no row to sit on, so the file header
 * lists them, each with its line and side. Native `<details>`: Enter and Space toggle it.
 */
export function DiffOutsideChips({ chips }: { chips: readonly Anno[] }) {
  if (chips.length === 0) return null;
  return (
    <details className="border-b border-line-soft px-3.5 py-1 font-sans text-sm text-(--ink-2)">
      <summary className="cursor-pointer rounded-sm outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50">
        {chips.length} chip{chips.length === 1 ? '' : 's'} outside the changed lines
      </summary>
      <ul className="mt-1 grid list-none gap-1 p-0" aria-label="Chips outside the changed lines">
        {chips.map((chip) => (
          <li key={chip.id} className="flex flex-wrap gap-x-2.5 gap-y-0.5 [overflow-wrap:anywhere]" title={chip.detail}>
            <span className="text-muted-foreground">
              line {chip.line}
              {chip.side === 'old' ? ' (before)' : ''}
            </span>
            <span>{chip.label}</span>
            {chip.approximate ? <span className="text-muted-foreground">approximate</span> : null}
            {chip.detail ? <span className="block text-muted-foreground">{chip.detail}</span> : null}
          </li>
        ))}
      </ul>
    </details>
  );
}
