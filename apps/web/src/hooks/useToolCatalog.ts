import { useEffect, useState } from 'react';
import type { ToolDescriptor } from '@fluid-coding/contracts';
import { codingApi } from '../api/coding';
import { errorMessage } from '../lib/agentWorkbench';

export interface ToolCatalogState {
  tools: ToolDescriptor[];
  error: string | null;
}

/** One request for the server-owned catalogue; never falls back to a hard-coded list. */
export function useToolCatalog(): ToolCatalogState {
  const [state, setState] = useState<ToolCatalogState>({ tools: [], error: null });

  useEffect(() => {
    let active = true;
    codingApi
      .tools()
      .then((tools) => {
        if (active) setState({ tools, error: null });
      })
      .catch((error: unknown) => {
        if (active) setState({ tools: [], error: errorMessage(error) });
      });
    return () => {
      active = false;
    };
  }, []);

  return state;
}
