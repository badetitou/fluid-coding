import { createContext, useContext, useEffect, useState, type ReactNode } from 'react';
import { apiMode } from '../api/client';
import { loadServerWorkspace } from '../data/loadServerWorkspace';
import type { WorkspaceData } from '../data/workspace';

type LoadState =
  | { status: 'loading' }
  | { status: 'error'; message: string }
  | { status: 'ready'; data: WorkspaceData };

const WorkspaceDataContext = createContext<WorkspaceData | null>(null);

export function WorkspaceDataProvider({ children }: { children: ReactNode }) {
  const [state, setState] = useState<LoadState>({ status: 'loading' });

  useEffect(() => {
    let active = true;
    // Demo data is a lazy chunk that only `pnpm dev` without VITE_API_MODE=server ever requests.
    const load: Promise<WorkspaceData> =
      apiMode === 'mock'
        ? import('../data/mockWorkspace').then((module) => module.mockWorkspace)
        : loadServerWorkspace();
    load.then(
      (data) => {
        if (active) setState({ status: 'ready', data });
      },
      (error: unknown) => {
        if (active) {
          setState({
            status: 'error',
            message: error instanceof Error ? error.message : 'unknown error',
          });
        }
      },
    );
    return () => {
      active = false;
    };
  }, []);

  if (state.status === 'loading') {
    return (
      <div className="workspace-state" role="status">
        Loading the workspace from fluid-server…
      </div>
    );
  }
  if (state.status === 'error') {
    return (
      <div className="workspace-state" role="alert">
        The workspace could not be loaded: {state.message}
      </div>
    );
  }
  return (
    <WorkspaceDataContext.Provider value={state.data}>{children}</WorkspaceDataContext.Provider>
  );
}

/** The loaded workspace. Only valid below WorkspaceDataProvider, which renders children once ready. */
export function useWorkspace(): WorkspaceData {
  const data = useContext(WorkspaceDataContext);
  if (!data) throw new Error('useWorkspace must be used inside WorkspaceDataProvider');
  return data;
}
