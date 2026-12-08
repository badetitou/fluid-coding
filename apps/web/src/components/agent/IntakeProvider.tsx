import { createContext, useContext, useEffect, useRef, type ReactNode } from 'react';
import { announceTaskCreated } from '../../lib/agentEvents';
import { useTaskComposer, type TaskComposerController } from '../../pages/now/useTaskComposer';
import { useAttachmentsContext } from './AttachmentsProvider';

const IntakeContext = createContext<TaskComposerController | null>(null);

/**
 * Owns the Create a task conversation for the whole shell. The panel unmounts when it closes; the
 * typed text, questions, proposal and any running intake live here and survive that.
 */
export function IntakeProvider({ children }: { children: ReactNode }) {
  const attachments = useAttachmentsContext();
  const controller = useTaskComposer(announceTaskCreated, undefined, attachments.attachments);
  // Clear chips once an intake send is accepted (phase moves to asking with a new request).
  const last = useRef(controller.request);
  useEffect(() => {
    if (controller.phase === 'asking' && controller.request !== last.current) {
      last.current = controller.request;
      attachments.clear();
    }
    if (controller.request !== last.current) last.current = controller.request;
  }, [controller.phase, controller.request, attachments]);
  return <IntakeContext.Provider value={controller}>{children}</IntakeContext.Provider>;
}

export function useIntake(): TaskComposerController {
  const controller = useContext(IntakeContext);
  if (!controller) throw new Error('useIntake needs an IntakeProvider above the agent panel');
  return controller;
}
