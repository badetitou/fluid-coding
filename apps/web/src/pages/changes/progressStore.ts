import { applyOps, type ReviewProgress, type ReviewProgressOp } from '../../api/reviewProgress';

export interface ProgressApi {
  load(): Promise<ReviewProgress>;
  save(ops: readonly ReviewProgressOp[], ifRevision: number): Promise<ReviewProgress>;
}

export interface ProgressSnapshot {
  phase: 'loading' | 'error' | 'ready';
  /** Load failure or the last refused write. */
  error: string | null;
  /** Server state with every unconfirmed write applied on top; null until the first load. */
  state: ReviewProgress | null;
}

const message = (cause: unknown): string => (cause instanceof Error ? cause.message : 'Request failed');

/**
 * Marks as the reviewer sees them. The server state is `confirmed`; each write is a batch applied on top
 * until the server answers. Writes go one at a time with the revision the server last confirmed. A refused
 * batch is dropped alone (later ones stay), and the state is refetched so the revision is fresh again.
 */
export function createProgressStore(api: ProgressApi, onChange: (snapshot: ProgressSnapshot) => void) {
  let confirmed: ReviewProgress | null = null;
  let loadError: string | null = null;
  let writeError: string | null = null;
  let loading = true;
  let batches: { ops: readonly ReviewProgressOp[] }[] = [];
  let chain: Promise<void> = Promise.resolve();
  let generation = 0;

  const snapshot = (): ProgressSnapshot => ({
    phase: loading ? 'loading' : confirmed ? 'ready' : 'error',
    error: writeError ?? loadError,
    state: confirmed ? batches.reduce((state, batch) => applyOps(state, batch.ops), confirmed) : null,
  });
  const emit = () => onChange(snapshot());

  async function load(): Promise<void> {
    const mine = ++generation;
    loading = true;
    loadError = null;
    writeError = null;
    emit();
    try {
      const state = await api.load();
      if (mine !== generation) return;
      confirmed = state;
    } catch (cause) {
      if (mine !== generation) return;
      loadError = message(cause);
    }
    loading = false;
    emit();
  }

  async function send(batch: { ops: readonly ReviewProgressOp[] }): Promise<void> {
    try {
      if (!confirmed) throw new Error('Progress is not loaded');
      confirmed = await api.save(batch.ops, confirmed.revision);
    } catch (cause) {
      writeError = message(cause);
      batches = batches.filter((candidate) => candidate !== batch);
      try {
        confirmed = await api.load();
      } catch {
        // Keep the previous state; the write error above is what the reviewer needs to see.
      }
      emit();
      return;
    }
    batches = batches.filter((candidate) => candidate !== batch);
    emit();
  }

  function apply(ops: readonly ReviewProgressOp[]): void {
    if (ops.length === 0) return;
    if (!confirmed) {
      writeError = loading
        ? 'Progress is still loading; try again in a moment.'
        : `Could not save: progress did not load${loadError ? ` (${loadError})` : ''}. Retry first.`;
      emit();
      return;
    }
    writeError = null;
    const batch = { ops };
    batches = [...batches, batch];
    emit();
    chain = chain.then(() => send(batch));
  }

  return { load, apply, snapshot, whenIdle: () => chain };
}
