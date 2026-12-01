import type { AgentTrustMode, ProjectTrust } from '@fluid-coding/contracts';

/**
 * The one choice the agent dock offers. `task` opens the issue intake ("Create a task"); `ask` and
 * `auto` open the agent chat and run at the matching trust.
 */
export type DockMode = 'auto' | 'ask' | 'task';

/** Shown left to right: auto · Ask · Create a task. */
export const DOCK_MODES: ReadonlyArray<{ id: DockMode; label: string }> = [
  { id: 'auto', label: 'auto' },
  { id: 'ask', label: 'Ask' },
  { id: 'task', label: 'Create a task' },
];

/** The mode when the project sets none, or its settings cannot be read. */
export const DEFAULT_DOCK_MODE: DockMode = 'task';

/** The hint under the mode selector; both composers name it as their description. */
export const MODE_HINT_ID = 'dock-mode-hint';

/*
 * The contract still names the trust values propose / edit / auto (renamed to task / ask / auto by the
 * sibling issue). These two tables are the only places that know the old names: the Record types make
 * the typecheck fail once the contract changes, so the rename cannot leave a stale mapping behind.
 */
const MODE_OF_TRUST: Record<AgentTrustMode & ProjectTrust, DockMode> = {
  propose: 'task',
  edit: 'ask',
  auto: 'auto',
};

const TRUST_OF_MODE: Record<DockMode, AgentTrustMode> = {
  task: 'propose',
  ask: 'edit',
  auto: 'auto',
};

/** The dock mode a project's default trust (or a run's trust) stands for. */
export function dockModeFromTrust(trust: ProjectTrust | AgentTrustMode): DockMode {
  return MODE_OF_TRUST[trust];
}

/**
 * The trust a mode stands for: the settings selects store it, and the dock keeps the workbench's run
 * trust on it, so Apply in the Changes tab follows the mode on screen (Create a task never applies).
 */
export function trustOfMode(mode: DockMode): AgentTrustMode {
  return TRUST_OF_MODE[mode];
}

/**
 * The mode to show once the project settings load: the project default, unless a mode was already
 * chosen (by the user, New task, Start work or History) while the request was in flight.
 */
export function modeOnProjectLoad(alreadyChosen: boolean, defaultTrust: ProjectTrust): DockMode | null {
  return alreadyChosen ? null : dockModeFromTrust(defaultTrust);
}

/** The label of a stored trust value, as the dock names it (settings and setup selects). */
export function trustLabel(trust: ProjectTrust | AgentTrustMode): string {
  const mode = dockModeFromTrust(trust);
  return DOCK_MODES.find((item) => item.id === mode)?.label ?? mode;
}

/** Whether the dock shows the intake pane (Create a task) rather than the agent chat. */
export function isIntakeMode(mode: DockMode): boolean {
  return mode === 'task';
}

/**
 * The mode to show a conversation in (a Start work run, a handoff, a History entry): the agent chat.
 * Ask or auto stays as chosen; Create a task falls back to Ask, the mode that never writes unasked.
 */
export function modeForConversation(mode: DockMode): DockMode {
  return isIntakeMode(mode) ? 'ask' : mode;
}

/** One line under the selector: what pressing Send will do. */
export function modeHint(mode: DockMode, projectName: string): string {
  switch (mode) {
    case 'task':
      return `The agent drafts a task for ${projectName}. Nothing is created until you confirm.`;
    case 'ask':
      return 'The agent answers questions and asks before it changes code.';
    case 'auto':
      return 'The agent answers questions and changes code without asking.';
  }
}
