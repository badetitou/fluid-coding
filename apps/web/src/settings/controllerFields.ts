import type {
  ChangesViewMode,
  ForgeKind,
  GeneralSettingsView,
  LlmProviderId,
  RailPosition,
  ThemeId,
} from '@fluid-coding/contracts';
import { pendingView, type GeneralSettingsState } from './autosave';
import type { CommandDrafts, TracingDraft } from './model';

export interface GeneralSettingsController {
  view: GeneralSettingsView | null;
  drafts: CommandDrafts;
  /** The default agent id from the registry. */
  defaultAgent: string | null;
  saving: boolean;
  saved: boolean;
  error: string | null;
  /** Optional for embedders that do not surface theme selection. */
  theme?: ThemeId;
  setTheme?(id: ThemeId): void;
  railPosition?: RailPosition;
  setRailPosition?(position: RailPosition): void;
  /** Optional for embedders that do not surface trace settings. */
  tracing?: TracingDraft;
  setTracing?(patch: Partial<TracingDraft>): void;
  /** Optional for embedders that do not surface the branch-delete confirmation. */
  confirmBranchDelete?: boolean;
  setConfirmBranchDelete?(enabled: boolean): void;
  /** Optional for embedders that do not surface the issue-close branch cleanup (#391). */
  cleanupClosedIssueBranches?: boolean;
  setCleanupClosedIssueBranches?(enabled: boolean): void;
  /** Optional for embedders that do not surface the Changes view mode. */
  changesViewMode?: ChangesViewMode;
  setChangesViewMode?(mode: ChangesViewMode): void;
  /** Optional for embedders that do not surface the forge plugin choice. */
  setForgePlugin?(provider: ForgeKind, pluginId: string): void;
  select(agentId: string): void;
  setCommand(id: LlmProviderId, command: string): void;
}

type ReadFields = Pick<
  GeneralSettingsController,
  | 'view'
  | 'drafts'
  | 'defaultAgent'
  | 'theme'
  | 'railPosition'
  | 'tracing'
  | 'confirmBranchDelete'
  | 'cleanupClosedIssueBranches'
  | 'changesViewMode'
>;

/** The read-only part of the controller, derived purely from the autosave state. */
export function controllerFields(state: GeneralSettingsState | null): ReadFields {
  return {
    view: state ? pendingView(state) : null,
    drafts: state?.drafts ?? {},
    defaultAgent: state?.defaultAgent ?? null,
    theme: state?.theme,
    railPosition: state?.railPosition,
    tracing: state?.tracing,
    confirmBranchDelete: state?.confirmBranchDelete,
    cleanupClosedIssueBranches: state?.cleanupClosedIssueBranches,
    changesViewMode: state?.changesViewMode,
  };
}
