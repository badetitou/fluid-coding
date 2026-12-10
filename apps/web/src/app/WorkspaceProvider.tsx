import { useCallback, useMemo, useRef, useState, type ReactNode } from 'react';
import { WorkspaceFilesContext, type WorkspaceFilesContextValue } from '../hooks/useWorkspaceFiles';
import { upsertFile, type WorkspaceFile } from '../lib/patches';
import { mockEditorFiles } from '../mock/editorFiles';
import { apiMode } from '../api/client';

interface WorkspaceProviderProps {
  children: ReactNode;
}

const cloneFiles = (files: WorkspaceFile[]): WorkspaceFile[] =>
  files.map((file) => ({ ...file }));

export function WorkspaceProvider({ children }: WorkspaceProviderProps) {
  // The server has no workspace-file endpoint yet: server builds start with no editable files.
  const [files, setFiles] = useState<WorkspaceFile[]>(() =>
    apiMode === 'mock' ? cloneFiles(mockEditorFiles) : [],
  );
  const filesRef = useRef(files);

  const commit = useCallback((next: WorkspaceFile[]) => {
    filesRef.current = next;
    setFiles(next);
  }, []);

  const setSource = useCallback(
    (path: string, source: string) => {
      commit(upsertFile(filesRef.current, { path, source }));
    },
    [commit],
  );

  const value = useMemo<WorkspaceFilesContextValue>(
    () => ({ files, setSource }),
    [files, setSource],
  );

  return <WorkspaceFilesContext.Provider value={value}>{children}</WorkspaceFilesContext.Provider>;
}
