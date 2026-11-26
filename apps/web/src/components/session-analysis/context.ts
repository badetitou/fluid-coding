import { createContext, useContext } from 'react';

export interface AnalysisActions {
  onToggleExpand(spanId: string): void;
  onSelect(nodeId: string): void;
}

const AnalysisActionsContext = createContext<AnalysisActions | null>(null);

export const AnalysisActionsProvider = AnalysisActionsContext.Provider;

export function useAnalysisActions(): AnalysisActions {
  const actions = useContext(AnalysisActionsContext);
  if (!actions) throw new Error('Trace components must be rendered inside the analysis canvas');
  return actions;
}
