/**
 * The dock History frames a conversation with the chat beam only while the agent answers in it.
 * Only the active conversation's turn state is known here, so other conversations never beam.
 */
export const historyBeamRuns = (sessionId: string, activeId: string | null, running: boolean): boolean =>
  running && activeId !== null && sessionId === activeId;
