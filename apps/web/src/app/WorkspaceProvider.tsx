import { useCallback, useMemo, useRef, useState, type ReactNode } from 'react';
import { WorkspaceFilesContext, type WorkspaceFilesContextValue } from '../hooks/useWorkspaceFiles';
import {
  applyPatchToFiles,
  upsertFile,
  type ApplicablePatch,
  type WorkspaceFile,
} from '../lib/patches';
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
  const [snapshots, setSnapshots] = useState<Record<string, WorkspaceFile[]>>({});
  const filesRef = useRef(files);
  const snapshotsRef = useRef(snapshots);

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

  const applyPatch = useCallback(
    (patch: ApplicablePatch, checkpointId: string) => {
      const before = cloneFiles(filesRef.current);
      const nextSnapshots = { ...snapshotsRef.current, [checkpointId]: before };
      snapshotsRef.current = nextSnapshots;
      setSnapshots(nextSnapshots);
      commit(applyPatchToFiles(before, patch));
    },
    [commit],
  );

  const restoreSnapshot = useCallback(
    (checkpointId: string): WorkspaceFile[] | null => {
      const snapshot = snapshotsRef.current[checkpointId];
      if (!snapshot) return null;
      const restored = cloneFiles(snapshot);
      commit(restored);
      return restored;
    },
    [commit],
  );

  const value = useMemo<WorkspaceFilesContextValue>(
    () => ({ files, setSource, applyPatch, restoreSnapshot }),
    [files, setSource, applyPatch, restoreSnapshot],
  );

  return <WorkspaceFilesContext.Provider value={value}>{children}</WorkspaceFilesContext.Provider>;
}
