import { lazy, Suspense } from 'react';
import type { MonacoEditorProps } from './MonacoEditor';

const MonacoEditor = lazy(() =>
  import('./MonacoEditor').then((module) => ({ default: module.MonacoEditor })),
);

/** The single dynamic import boundary that keeps Monaco out of the initial chunk. */
export function MonacoEditorBoundary(props: MonacoEditorProps) {
  return (
    <Suspense fallback={<div className="editor-loading">Loading local Monaco editor…</div>}>
      <MonacoEditor {...props} />
    </Suspense>
  );
}
