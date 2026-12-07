import { tokenizeLine } from '../../lib/codeTokens';
import type { Anno, DiffRow } from './model';

const SIGNS = { add: '+', del: '−', ctx: ' ', hunk: '' } as const;

/** Wording of how sure the plugin is: approximate is a flag, never hidden. */
export function certainty(a: Anno): string {
  return a.approximate ? `${a.confidence}, approximate` : a.confidence;
}

function Chip({ note, open, onToggle }: { note: Anno; open: boolean; onToggle: (id: string) => void }) {
  return (
    <button
      type="button"
      className="diff-chip"
      data-confidence={note.confidence}
      data-chip={note.id}
      aria-expanded={open}
      title={`${note.source}: ${certainty(note)}`}
      onClick={() => onToggle(note.id)}
    >
      <span className="diff-chip-label">{note.label}</span>
      {note.approximate ? <span className="diff-chip-flag">approx.</span> : null}
    </button>
  );
}

function Fold({ row, onToggle }: { row: Extract<DiffRow, { kind: 'fold' }>; onToggle: (key: string) => void }) {
  const { note } = row;
  const why = `${note.foldReason ?? 'fold'}${note.approximate ? ', approximate' : ''}`;
  if (row.locked) {
    return (
      <div className="diff-fold is-locked" data-row={row.key}>
        <span className="diff-fold-label">{note.label}</span>
        <span className="diff-fold-meta">{why}: shown open because the plugin is not certain ({note.confidence})</span>
      </div>
    );
  }
  const lines = `${row.hidden} unchanged line${row.hidden === 1 ? '' : 's'}`;
  return (
    <div className="diff-fold" data-row={row.key} data-open={row.open || undefined}>
      <button type="button" className="diff-fold-toggle" aria-expanded={row.open} onClick={() => onToggle(row.key)}>
        <span className="diff-fold-caret" aria-hidden="true" />
        <span className="diff-fold-label">{note.label}</span>
        <span className="diff-fold-meta">
          {why} · {row.open ? `hide ${lines}` : `show ${lines}`}
        </span>
      </button>
    </div>
  );
}

/** One row of the diff: a hunk header, a code line with its chips, a fold, or an opened chip detail. */
export function DiffRowView({ row, opened, onToggle }: { row: DiffRow; opened: ReadonlySet<string>; onToggle: (key: string) => void }) {
  if (row.kind === 'hunk') {
    return (
      <div className="diff-hunk" data-row={row.key}>
        {row.text}
      </div>
    );
  }
  if (row.kind === 'fold') return <Fold row={row} onToggle={onToggle} />;
  if (row.kind === 'detail') {
    return (
      <div className="diff-detail" data-row={row.key} role="note">
        <strong>{row.note.label}</strong> · {row.note.source} · {certainty(row.note)}
        {row.note.detail ? <span className="diff-detail-text">{row.note.detail}</span> : null}
      </div>
    );
  }
  const { line } = row;
  return (
    <div className={`diff-line ${line.kind}`} data-row={row.key} data-noted={row.chips.length > 0 || undefined}>
      <span className="diff-num" aria-hidden="true">
        {line.old ?? ''}
      </span>
      <span className="diff-num" aria-hidden="true">
        {line.new ?? ''}
      </span>
      <span className="diff-sign" aria-hidden="true">
        {SIGNS[line.kind]}
      </span>
      <code className="diff-code">
        {tokenizeLine(line.text).map((token, index) => (
          <span key={index} className={`tok tok-${token.kind}`}>
            {token.text}
          </span>
        ))}
      </code>
      {row.chips.length > 0 ? (
        <span className="diff-chips">
          {row.chips.map((chip) => (
            <Chip key={chip.id} note={chip} open={opened.has(chip.id)} onToggle={onToggle} />
          ))}
        </span>
      ) : null}
    </div>
  );
}
