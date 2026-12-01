import { createContext, useContext, type ReactNode } from 'react';
import { announceTaskCreated } from '../../lib/agentEvents';
import { useTaskComposer, type TaskComposerController } from '../../pages/now/useTaskComposer';

const IntakeContext = createContext<TaskComposerController | null>(null);

/**
 * Owns the Create a task conversation for the whole shell. The panel unmounts when it closes; the
 * typed text, questions, proposal and any running intake live here and survive that.
 */
export function IntakeProvider({ children }: { children: ReactNode }) {
  const controller = useTaskComposer(announceTaskCreated);
  return <IntakeContext.Provider value={controller}>{children}</IntakeContext.Provider>;
}

export function useIntake(): TaskComposerController {
  const controller = useContext(IntakeContext);
  if (!controller) throw new Error('useIntake needs an IntakeProvider above the agent panel');
  return controller;
}
