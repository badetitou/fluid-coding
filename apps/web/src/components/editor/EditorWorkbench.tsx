import { useState } from 'react';
import { useWorkspaceFiles } from '../../hooks/useWorkspaceFiles';
import { monacoLanguageFromPath, vscodeUrl } from '../../lib/editor';
import { useWorkspace } from '../../app/WorkspaceDataProvider';
import { Panel } from '../Panel';
import { Pill } from '../Pill';
import { FileTabs } from './FileTabs';
import { LanguageProviderPanel } from './LanguageProviderPanel';
import { MonacoEditorBoundary } from './MonacoEditorBoundary';

export function EditorWorkbench() {
  const { repo } = useWorkspace();
  const { files, setSource } = useWorkspaceFiles();
  const [activePath, setActivePath] = useState(files[0]?.path ?? '');
  const active = files.find((file) => file.path === activePath) ?? files[0];
  if (!active) return <p className="empty-state">No workspace files are available.</p>;

  return (
    <div className="editor-workbench">
      <FileTabs files={files} activePath={active.path} onSelect={setActivePath} />
      <Panel
        className="editor-panel"
        title="Editor"
        subtitle={`${active.path} · ${monacoLanguageFromPath(active.path)}`}
        flush
        actions={
          <>
            <Pill tone="violet">local Monaco</Pill>
            <a
              className="btn btn-small"
              href={repo.root !== null ? vscodeUrl(repo.root, active.path) : undefined}
              title="Open this file in the VS Code desktop app"
            >
              Open in VS Code
            </a>
          </>
        }
      >
        <div className="editor-surface">
          <MonacoEditorBoundary
            path={active.path}
            value={active.source}
            language={monacoLanguageFromPath(active.path)}
            onChange={(source) => setSource(active.path, source)}
          />
        </div>
      </Panel>
      <LanguageProviderPanel path={active.path} source={active.source} />
    </div>
  );
}
