import type {
  ChangesViewMode,
  GeneralSettingsPatch,
  GeneralSettingsView,
  LlmProviderId,
  RailPosition,
  ThemeId,
} from '@fluid-coding/contracts';
import { applyPatchToView, buildGeneralPatch, type CommandDrafts, type TracingDraft } from './model';

/** Local state: a confirmed server view plus the edits already shown to the user. */
export interface GeneralSettingsState {
  view: GeneralSettingsView;
  /** The default agent id from the registry. */
  defaultAgent: string | null;
  drafts: CommandDrafts;
  theme: ThemeId;
  railPosition: RailPosition;
  tracing: TracingDraft;
  confirmBranchDelete: boolean;
  /** Closing an issue removes its worktree and merged branch (#391). */
  cleanupClosedIssueBranches: boolean;
  changesViewMode: ChangesViewMode;
}

export type GeneralSettingsChange =
  | { kind: 'select'; id: string }
  | { kind: 'theme'; id: ThemeId }
  | { kind: 'rail'; position: RailPosition }
  | { kind: 'tracing'; patch: Partial<TracingDraft> }
  | { kind: 'confirmBranchDelete'; enabled: boolean }
  | { kind: 'cleanupClosedIssueBranches'; enabled: boolean }
  | { kind: 'changesViewMode'; mode: ChangesViewMode }
  | { kind: 'command'; id: LlmProviderId; command: string };

interface GeneralSettingsTransition {
  state: GeneralSettingsState;
  patch: GeneralSettingsPatch;
  /** What the UI should show now, before the server confirms the write. */
  view: GeneralSettingsView;
}

export function initialGeneralState(view: GeneralSettingsView): GeneralSettingsState {
  return {
    view,
    defaultAgent: view.defaultAgent,
    drafts: {},
    theme: view.theme,
    railPosition: view.railPosition,
    tracing: {
      sessionTracing: view.sessionTracing,
      captureGenAiContent: view.captureGenAiContent,
    },
    confirmBranchDelete: view.confirmBranchDelete,
    cleanupClosedIssueBranches: view.cleanupClosedIssueBranches,
    changesViewMode: view.changesViewMode,
  };
}

function reduce(state: GeneralSettingsState, change: GeneralSettingsChange): GeneralSettingsState {
  switch (change.kind) {
    case 'select':
      return { ...state, defaultAgent: change.id };
    case 'theme':
      return { ...state, theme: change.id };
    case 'rail':
      return { ...state, railPosition: change.position };
    case 'tracing':
      return { ...state, tracing: { ...state.tracing, ...change.patch } };
    case 'confirmBranchDelete':
      return { ...state, confirmBranchDelete: change.enabled };
    case 'cleanupClosedIssueBranches':
      return { ...state, cleanupClosedIssueBranches: change.enabled };
    case 'changesViewMode':
      return { ...state, changesViewMode: change.mode };
    case 'command':
      return { ...state, drafts: { ...state.drafts, [change.id]: change.command } };
  }
}

function patchFor(state: GeneralSettingsState): GeneralSettingsPatch {
  return buildGeneralPatch(
    state.view,
    state.defaultAgent,
    state.drafts,
    state.theme,
    state.railPosition,
    state.tracing,
    state.confirmBranchDelete,
    state.changesViewMode,
    state.cleanupClosedIssueBranches,
  );
}

/** Rebuilds the view that the UI and the Agent dock should see immediately. */
export function pendingView(state: GeneralSettingsState): GeneralSettingsView {
  return applyPatchToView(state.view, patchFor(state));
}

/** Applies a change in memory and returns the patch to persist, without any I/O. */
export function changeGeneralSettings(
  current: GeneralSettingsState,
  change: GeneralSettingsChange,
): GeneralSettingsTransition {
  const state = reduce(current, change);
  const patch = patchFor(state);
  return { state, patch, view: applyPatchToView(state.view, patch) };
}
