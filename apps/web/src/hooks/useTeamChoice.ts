import { useCallback, useSyncExternalStore } from 'react';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { browserTeamStorage, readTeamChoice, writeTeamChoice } from '../lib/teamChoiceStore';

const listeners = new Set<() => void>();

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  // Another tab changing the preference reaches this one through the storage event.
  window.addEventListener('storage', listener);
  return () => {
    listeners.delete(listener);
    window.removeEventListener('storage', listener);
  };
}

/**
 * The team chosen for this project, shared by the dock picker and every Start Work action so they
 * can never disagree. Null means no team. The stored id is not checked against the team list
 * here: the picker does that and clears an id that vanished.
 */
export function useTeamChoice(): { choice: string | null; setChoice(id: string | null): void } {
  const { projectId } = useWorkspace();
  const choice = useSyncExternalStore(
    subscribe,
    () => readTeamChoice(browserTeamStorage(), projectId),
    () => null,
  );
  const setChoice = useCallback(
    (id: string | null) => {
      writeTeamChoice(browserTeamStorage(), projectId, id);
      listeners.forEach((listener) => listener());
    },
    [projectId],
  );
  return { choice, setChoice };
}
