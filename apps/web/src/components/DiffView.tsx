import { useCallback, useMemo, useState } from 'react';
import type { FileChange } from '../mock/data';
import { DiffContent, type Jump } from './diff/DiffContent';
import { DiffHeader } from './diff/DiffHeader';
import { DiffNotesBar } from './diff/DiffNotesBar';
import { DiffOutsideChips } from './diff/DiffOutsideChips';
import { buildRows, noteRowIndices, notesFor, outsideChips } from './diff/model';
import type { AnnotationSource } from './diff/useDiffAnnotations';

interface DiffViewProps {
  file: FileChange;
  /** Annotation answers of the review plugins; absent means the page shows none. */
  source?: AnnotationSource;
  /** The file changed since it was marked viewed: no fold may hide any of it. */
  changedSinceViewed?: boolean;
  onRetry?: () => void;
}

const NO_SOURCE: AnnotationSource = { phase: 'none' };
const noop = () => undefined;

/** One file's unified diff: header, annotation status, and the virtualised lines with chips and folds. */
export function DiffView({ file, source = NO_SOURCE, changedSinceViewed = false, onRetry = noop }: DiffViewProps) {
  const [wrap, setWrap] = useState(false);
  const [opened, setOpened] = useState<ReadonlySet<string>>(() => new Set<string>());
  const [jump, setJump] = useState<Jump | null>(null);
  const [cursor, setCursor] = useState(-1);

  const notes = useMemo(() => (source.phase === 'ready' ? notesFor(file.path, source.answers) : null), [source, file.path]);
  const outside = useMemo(() => (notes ? outsideChips(file.lines, notes.chips) : []), [notes, file.lines]);
  const empty = useMemo(() => notesFor(file.path, []), [file.path]);
  const rows = useMemo(
    () => buildRows(file.lines, notes ?? empty, { opened, protectAll: changedSinceViewed }),
    [file.lines, notes, empty, opened, changedSinceViewed],
  );
  const toggle = useCallback(
    (key: string) =>
      setOpened((current) => {
        const next = new Set(current);
        if (!next.delete(key)) next.add(key);
        return next;
      }),
    [],
  );
  const next = useCallback(() => {
    const targets = noteRowIndices(rows);
    if (targets.length === 0) return;
    const at = targets.find((index) => index > cursor) ?? (targets[0] as number);
    setCursor(at);
    setJump((current) => ({ row: at, nonce: (current?.nonce ?? 0) + 1 }));
  }, [rows, cursor]);

  return (
    <section className="diff" aria-label={`Unified diff for ${file.path}`}>
      <DiffHeader file={file} wrap={wrap} onWrap={setWrap} />
      <DiffNotesBar source={source} notes={notes} onNext={next} onRetry={onRetry} />
      <DiffOutsideChips chips={outside} />
      {file.lines.length === 0 ? (
        <p className="diff-notes" role="status">
          No lines to show for this file.
        </p>
      ) : (
        <DiffContent rows={rows} opened={opened} wrap={wrap} onToggle={toggle} jump={jump} />
      )}
    </section>
  );
}
