import type {
  AgentResponse,
  AgentTrustMode,
  CheckpointList,
  NarrativeResponse,
  PluginManifest,
} from '@fluid-coding/contracts';
import type { ApplicablePatch } from './patches';

export interface AgentWorkbenchState {
  plugins: PluginManifest[];
  pluginId: string;
  taskKey: string;
  prompt: string;
  trust: AgentTrustMode;
  narrativeId: string;
  response: AgentResponse | null;
  checkpoints: CheckpointList;
  narrative: NarrativeResponse | null;
  applied: string[];
  busy: boolean;
  error: string | null;
  notice: string | null;
}

export const initialAgentWorkbenchState: AgentWorkbenchState = {
  plugins: [],
  pluginId: 'fake',
  taskKey: 'local:12',
  prompt: 'Add deterministic orphan detection and leave a reviewable patch.',
  trust: 'propose',
  narrativeId: 'deterministic',
  response: null,
  checkpoints: [],
  narrative: null,
  applied: [],
  busy: false,
  error: null,
  notice: null,
};

export type AgentWorkbenchAction =
  | { type: 'plugins'; value: PluginManifest[] }
  | { type: 'plugin'; value: string }
  | { type: 'taskKey'; value: string }
  | { type: 'prompt'; value: string }
  | { type: 'trust'; value: AgentTrustMode }
  | { type: 'narrativeId'; value: string }
  | { type: 'busy'; value: boolean }
  | { type: 'error'; value: string | null }
  | { type: 'notice'; value: string | null }
  | { type: 'run'; value: AgentResponse }
  | { type: 'checkpoints'; value: CheckpointList }
  | { type: 'narrative'; value: NarrativeResponse }
  | { type: 'applied'; value: string };

export function agentWorkbenchReducer(
  state: AgentWorkbenchState,
  action: AgentWorkbenchAction,
): AgentWorkbenchState {
  switch (action.type) {
    case 'plugins':
      return { ...state, plugins: action.value };
    case 'plugin':
      return { ...state, pluginId: action.value };
    case 'taskKey':
      return { ...state, taskKey: action.value };
    case 'prompt':
      return { ...state, prompt: action.value };
    case 'trust':
      return { ...state, trust: action.value };
    case 'narrativeId':
      return { ...state, narrativeId: action.value };
    case 'busy':
      return { ...state, busy: action.value };
    case 'error':
      return { ...state, error: action.value };
    case 'notice':
      return { ...state, notice: action.value };
    case 'run':
      return {
        ...state,
        response: action.value,
        narrative: null,
        applied: [],
        error: null,
        notice: `${action.value.agent} returned ${action.value.patches.length} patch(es).`,
      };
    case 'checkpoints':
      return { ...state, checkpoints: action.value };
    case 'narrative':
      return { ...state, narrative: action.value };
    case 'applied':
      return {
        ...state,
        applied: state.applied.includes(action.value)
          ? state.applied
          : [...state.applied, action.value],
      };
    default:
      return state;
  }
}

export function patchesFromResponse(response: AgentResponse | null): ApplicablePatch[] {
  return response?.patches ?? [];
}

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
