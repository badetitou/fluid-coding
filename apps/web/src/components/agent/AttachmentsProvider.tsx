import { createContext, useContext, type ReactNode } from 'react';
import { useAttachments, type AttachmentsController } from '../../hooks/useAttachments';

const AttachmentsContext = createContext<AttachmentsController | null>(null);

/** Owns the composer attachment chips for the whole shell so both Ask/auto and Create a task can use them. */
export function AttachmentsProvider({ children }: { children: ReactNode }) {
  const controller = useAttachments();
  return <AttachmentsContext.Provider value={controller}>{children}</AttachmentsContext.Provider>;
}

export function useAttachmentsContext(): AttachmentsController {
  const ctx = useContext(AttachmentsContext);
  if (!ctx) throw new Error('useAttachmentsContext needs an AttachmentsProvider');
  return ctx;
}
