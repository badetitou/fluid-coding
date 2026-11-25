import { createContext, useContext } from 'react';
import type { ApplicablePatch, WorkspaceFile } from '../lib/patches';

export interface WorkspaceFilesContextValue {
  files: WorkspaceFile[];
  setSource(path: string, source: string): void;
  applyPatch(patch: ApplicablePatch, checkpointId: string): void;
  restoreSnapshot(checkpointId: string): WorkspaceFile[] | null;
}

export const WorkspaceFilesContext = createContext<WorkspaceFilesContextValue | null>(null);

export function useWorkspaceFiles(): WorkspaceFilesContextValue {
  const value = useContext(WorkspaceFilesContext);
  if (!value) throw new Error('useWorkspaceFiles must be used inside WorkspaceProvider');
  return value;
}
