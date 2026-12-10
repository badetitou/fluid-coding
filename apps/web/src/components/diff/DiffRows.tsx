import { tokenizeLine } from '../../lib/codeTokens';
import { ChevronRight } from 'lucide-react';
import { cn } from '@/lib/utils';
import type { Anno, DiffRow } from './model';

const SIGNS = { add: '+', del: '−', ctx: ' ', hunk: '' } as const;

/** Wording of how sure the plugin is: approximate is a flag, never hidden. */
export function certainty(a: Anno): string {
  return a.approximate ? `${a.confidence}, approximate` : a.confidence;
}

const sticky = 'sticky left-0 box-border w-[100cqw]';

function Chip({ note, open, onToggle }: { note: Anno; open: boolean; onToggle: (id: string) => void }) {
  return (
    <button
      type="button"
      className={cn(
        'inline-flex min-h-5 max-w-[28ch] cursor-pointer items-center gap-1.5 rounded-sm border bg-secondary px-2 text-xs text-(--ink-2) outline-none',
        'hover:border-info hover:bg-info/10 hover:text-info focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-expanded:border-info aria-expanded:bg-info/10 aria-expanded:text-info',
        note.confidence === 'low' && 'border-dashed',
      )}
      data-confidence={note.confidence}
      data-chip={note.id}
      aria-expanded={open}
      title={`${note.source}: ${certainty(note)}`}
      onClick={() => onToggle(note.id)}
    >
      <span className="truncate">{note.label}</span>
      {note.approximate ? <span className="text-warning">approx.</span> : null}
    </button>
  );
}

function Fold({ row, onToggle }: { row: Extract<DiffRow, { kind: 'fold' }>; onToggle: (key: string) => void }) {
  const { note } = row;
  const why = `${note.foldReason ?? 'fold'}${note.approximate ? ', approximate' : ''}`;
  const frame = cn(sticky, 'border-y border-line-soft bg-info/10 font-sans text-sm text-info');
  if (row.locked) {
    return (
      <div className={cn(frame, 'flex flex-wrap gap-x-2.5 gap-y-1 px-3.5 py-1')} data-row={row.key}>
        <span className="min-w-0 [overflow-wrap:anywhere]">{note.label}</span>
        <span className="text-muted-foreground">{why}: shown open because the plugin is not certain ({note.confidence})</span>
      </div>
    );
  }
  const lines = `${row.hidden} unchanged line${row.hidden === 1 ? '' : 's'}`;
  return (
    <div className={frame} data-row={row.key} data-open={row.open || undefined}>
      <button
        type="button"
        className="flex min-h-7 w-full cursor-pointer flex-wrap items-center gap-2 px-3.5 py-1 text-left outline-none hover:bg-info/10 focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:ring-inset min-[721px]:flex-nowrap"
        aria-expanded={row.open}
        onClick={() => onToggle(row.key)}
      >
        <ChevronRight aria-hidden="true" className={cn('size-3.5 flex-none transition-transform duration-150 motion-reduce:transition-none', row.open && 'rotate-90')} />
        <span className="min-w-0 [overflow-wrap:anywhere]">{note.label}</span>
        <span className="text-muted-foreground min-[721px]:ml-auto min-[721px]:text-right">
          {why} · {row.open ? `hide ${lines}` : `show ${lines}`}
        </span>
      </button>
    </div>
  );
}

const detailText = 'block text-muted-foreground';
const lineKind = { add: 'bg-success/10', del: 'bg-destructive/10', ctx: '', hunk: '' } as const;
const signKind = { add: 'text-success', del: 'text-destructive', ctx: 'text-muted-foreground', hunk: '' } as const;

/** One row of the diff: a hunk header, a code line with its chips, a fold, or an opened chip detail. */
export function DiffRowView({ row, opened, onToggle }: { row: DiffRow; opened: ReadonlySet<string>; onToggle: (key: string) => void }) {
  if (row.kind === 'hunk') {
    return (
      <div
        className="bg-info/10 px-3.5 py-1 font-mono text-sm whitespace-pre text-info group-data-[wrapped]/diff:whitespace-pre-wrap group-data-[wrapped]/diff:[overflow-wrap:anywhere]"
        data-row={row.key}
      >
        {row.text}
      </div>
    );
  }
  if (row.kind === 'fold') return <Fold row={row} onToggle={onToggle} />;
  if (row.kind === 'detail') {
    return (
      <div
        className={cn(sticky, 'border-b border-line-soft bg-secondary py-1 pr-3.5 pl-3.5 font-sans text-sm text-(--ink-2) [overflow-wrap:anywhere] min-[721px]:pl-25')}
        data-row={row.key}
        role="note"
      >
        <strong>{row.note.label}</strong> · {row.note.source} · {certainty(row.note)}
        {row.note.detail ? <span className={detailText}>{row.note.detail}</span> : null}
      </div>
    );
  }
  const { line } = row;
  const num = 'pr-2 text-right text-muted-foreground select-none';
  return (
    <div
      className={cn(
        'grid grid-cols-[34px_34px_14px_minmax(0,1fr)] items-baseline group-data-[wrapped]/diff:items-start min-[721px]:grid-cols-[42px_42px_16px_minmax(0,1fr)_auto]',
        lineKind[line.kind],
        row.chips.length > 0 && 'shadow-[inset_3px_0_0_var(--color-info)]',
      )}
      data-row={row.key}
      data-noted={row.chips.length > 0 || undefined}
    >
      <span className={num} aria-hidden="true">
        {line.old ?? ''}
      </span>
      <span className={num} aria-hidden="true">
        {line.new ?? ''}
      </span>
      <span className={signKind[line.kind]} aria-hidden="true">
        {SIGNS[line.kind]}
      </span>
      <code className="whitespace-pre group-data-[wrapped]/diff:whitespace-pre-wrap group-data-[wrapped]/diff:[overflow-wrap:anywhere]">
        {tokenizeLine(line.text).map((token, index) => (
          <span key={index} className={`tok tok-${token.kind}`}>
            {token.text}
          </span>
        ))}
      </code>
      {row.chips.length > 0 ? (
        <span className="col-start-4 inline-flex flex-wrap items-center gap-1 px-0 pt-0.5 pb-1 min-[721px]:sticky min-[721px]:right-0 min-[721px]:z-[1] min-[721px]:col-start-5 min-[721px]:bg-background min-[721px]:px-2.5 min-[721px]:py-0">
          {row.chips.map((chip) => (
            <Chip key={chip.id} note={chip} open={opened.has(chip.id)} onToggle={onToggle} />
          ))}
        </span>
      ) : null}
    </div>
  );
}
