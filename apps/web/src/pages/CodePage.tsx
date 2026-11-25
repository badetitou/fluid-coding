import { useState } from 'react';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { CodeViewer } from '../components/CodeViewer';
import { EditorWorkbench } from '../components/editor/EditorWorkbench';
import { EmptyState } from '../components/EmptyState';
import { MillerColumns } from '../components/MillerColumns';
import { PageHeader } from '../components/PageHeader';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { useMiller } from '../hooks/useMiller';
import { defaultMillerSelection, selectedTags } from '../lib/code';
import type { MillerSelection } from '../lib/code';

type CodeMode = 'index' | 'editor';

export function CodePage() {
  const ws = useWorkspace();
  const [selection, setSelection] = useState<MillerSelection>(defaultMillerSelection);
  const [mode, setMode] = useState<CodeMode>('index');
  const miller = useMiller(selection);
  const listing = miller.status === 'ready' ? miller.listing : null;

  return (
    <div className="page">
      <PageHeader
        eyebrow="code · miller columns"
        title="Inspect the symbols"
        description="Inspect packages, classes and methods, or switch to the local editor. The browser never parses the graph; it renders the server's symbol slice."
        actions={
          <>
            <div className="segmented code-mode" aria-label="Code surface">
              <button
                type="button"
                className="filter-btn"
                data-active={mode === 'index'}
                onClick={() => setMode('index')}
              >
                Index
              </button>
              <button
                type="button"
                className="filter-btn"
                data-active={mode === 'editor'}
                onClick={() => setMode('editor')}
              >
                Editor
              </button>
            </div>
            {ws.source === 'mock' ? (
              <div className="header-pills">
                <Pill tone="muted">demo slice · src/tags</Pill>
              </div>
            ) : null}
          </>
        }
      />

      {mode === 'editor' ? (
        <EditorWorkbench />
      ) : (
        <div className="code-workbench">
          <Panel className="miller-panel" title="Index" subtitle="packages → classes → methods" flush>
            {listing ? (
              <MillerColumns listing={listing} selection={selection} onSelect={setSelection} />
            ) : null}
          </Panel>

          <Panel className="code-panel" title="Source" subtitle={listing?.file ?? '—'} flush>
            {miller.status === 'loading' ? <p className="muted">Loading the code slice…</p> : null}
            {miller.status === 'error' ? (
              <EmptyState title="Code slice unavailable" detail={miller.message} />
            ) : null}
            {listing ? (
              <CodeViewer
                path={listing.file ?? ''}
                tags={selectedTags(listing, selection.method)}
                lines={listing.code}
              />
            ) : null}
          </Panel>
        </div>
      )}

      <p className="page-footnote">
        {mode === 'editor'
          ? 'The editor is loaded from the local Monaco package in its own chunk. Hover and go-to-definition use a static declaration index — no external language server.'
          : ws.source === 'mock'
            ? 'Demo slice: the miller columns come from a static fixture.'
            : 'Packages are directories of indexed files. Classes and methods come from the code graph; the source is read from the repo on each selection.'}
      </p>
    </div>
  );
}
