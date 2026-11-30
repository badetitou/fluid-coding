/**
 * Where the chosen team is kept: a per-project, per-browser preference, not repository state.
 * Kept apart from `teamPick.ts` because Home and Start Work read it from eager code. Every
 * storage access can throw (private window, blocked site data), so each one is guarded.
 */

export type TeamStorage = Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>;

/** The browser's localStorage, or null when it is missing or inaccessible. */
export function browserTeamStorage(): TeamStorage | null {
  try {
    return typeof window === 'undefined' ? null : window.localStorage;
  } catch {
    return null;
  }
}

const KEY_PREFIX = 'fluid.team.';

export const teamChoiceKey = (projectId: string | null): string => `${KEY_PREFIX}${projectId ?? 'none'}`;

export function readTeamChoice(storage: TeamStorage | null | undefined, projectId: string | null): string | null {
  if (!storage || projectId === null) return null;
  try {
    const value = storage.getItem(teamChoiceKey(projectId))?.trim();
    return value ? value : null;
  } catch (error) {
    console.warn('fluid: team preference unavailable', error);
    return null;
  }
}

/** Persists the choice; `null` clears it. A failed write only loses the preference. */
export function writeTeamChoice(storage: TeamStorage | null | undefined, projectId: string | null, id: string | null): void {
  if (!storage || projectId === null) return;
  try {
    if (id) storage.setItem(teamChoiceKey(projectId), id);
    else storage.removeItem(teamChoiceKey(projectId));
  } catch (error) {
    console.warn('fluid: team preference unavailable', error);
  }
}

/** The `team` query value of a start; `undefined` leaves the query off. */
export function teamQuery(team: string | null | undefined): string | undefined {
  const value = team?.trim();
  return value ? value : undefined;
}

/** The saved choice for Start Work on Home: a minimal read for eager code, silent on a blocked storage. */
export function savedTeamChoice(projectId: string | null): string | null {
  try {
    return projectId === null ? null : localStorage.getItem(teamChoiceKey(projectId)) || null;
  } catch {
    return null;
  }
}
