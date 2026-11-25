import { useState } from 'react';
import { CodeViewer } from '../components/CodeViewer';
import { EditorWorkbench } from '../components/editor/EditorWorkbench';
import { MillerColumns } from '../components/MillerColumns';
import { PageHeader } from '../components/PageHeader';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { defaultMillerSelection, selectionPath } from '../lib/code';
import type { MillerSelection } from '../lib/code';
import { miller } from '../mock/data';

function selectionTags(selection: MillerSelection): string[] {
  const klass = miller.classes.find((item) => item.name === selection.className);
  const method = miller.methods.find((item) => item.name === selection.method);
  return [...new Set([...(klass?.tags ?? []), ...(method?.tags ?? [])])];
}

type CodeMode = 'index' | 'editor';

export function CodePage() {
  const [selection, setSelection] = useState<MillerSelection>(defaultMillerSelection);
  const [mode, setMode] = useState<CodeMode>('index');
  const path = selectionPath(selection);
  const tags = selectionTags(selection);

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
            <div className="header-pills">
              <Pill tone="accent" dot>
                TypeScript indexed
              </Pill>
              <Pill tone="muted">demo slice · src/tags</Pill>
            </div>
          </>
        }
      />

      {mode === 'editor' ? (
        <EditorWorkbench />
      ) : (
        <div className="code-workbench">
          <Panel
            className="miller-panel"
            title="Index"
            subtitle="packages → classes → methods"
            flush
          >
            <MillerColumns selection={selection} onSelect={setSelection} />
          </Panel>

          <Panel
            className="code-panel"
            title="Source"
            subtitle={`${selection.className} · ${selection.method}`}
            flush
          >
            <CodeViewer path={path} tags={tags} lines={miller.code} />
          </Panel>
        </div>
      )}

      <p className="page-footnote">
        {mode === 'editor'
          ? 'The editor is loaded from the local Monaco package in its own chunk. Hover and go-to-definition use a static declaration index — no external language server.'
          : 'Miller columns are a static fixture: selecting another package keeps the demo class list. Live per-package slices arrive with /api/cell-symbols.'}
      </p>
    </div>
  );
}
