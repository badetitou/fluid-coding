import {
  setupGuidedInputSchema,
  type SetupApplyResult,
  type SetupGuidedInput,
  type SetupProposal,
  type SetupStatus,
} from '@fluid-coding/contracts';
import { seedGuidedFromDetection } from './setupSeed';
import type { SetupMode } from './setupCore';
import { clearSentText } from './chatInput';

export interface SetupState {
  mode: SetupMode;
  guided: SetupGuidedInput;
  chatText: string;
  status: SetupStatus | null;
  proposal: SetupProposal | null;
  allowedPermissions: string[];
  busy: boolean;
  applying: boolean;
  applied: SetupApplyResult | null;
  error: string | null;
  /** True once detected facts have seeded the form; never re-seed after that. */
  detectionSeeded: boolean;
  guidedDirty: boolean;
}

export type SetupAction =
  | { type: 'mode'; value: SetupMode }
  | { type: 'guided'; value: Partial<SetupGuidedInput> }
  | { type: 'chatText'; value: string }
  /** A chat proposal came back: the field is cleared unless the user typed something else meanwhile. */
  | { type: 'chatSent'; value: string }
  | { type: 'status'; value: SetupStatus }
  | { type: 'proposal'; value: SetupProposal }
  | { type: 'permission'; permission: string; allowed: boolean }
  | { type: 'busy'; value: boolean }
  | { type: 'applying'; value: boolean }
  | { type: 'applied'; value: SetupApplyResult }
  | { type: 'error'; value: string | null };

export const initialState: SetupState = {
  mode: 'guided',
  guided: setupGuidedInputSchema.parse({ repos: [{ repoKey: 'app', path: '.' }] }),
  chatText: '',
  status: null,
  proposal: null,
  allowedPermissions: [],
  busy: false,
  applying: false,
  applied: null,
  error: null,
  detectionSeeded: false,
  guidedDirty: false,
};

export function setupReducer(state: SetupState, action: SetupAction): SetupState {
  switch (action.type) {
    case 'mode':
      return { ...state, mode: action.value, error: null };
    case 'guided':
      return {
        ...state,
        guided: { ...state.guided, ...action.value },
        guidedDirty: true,
        error: null,
      };
    case 'chatText':
      return { ...state, chatText: action.value, error: null };
    case 'chatSent':
      return { ...state, chatText: clearSentText(state.chatText, action.value) };
    case 'status': {
      const seeded = seedGuidedFromDetection(state.guided, action.value.detectedWorkspace, {
        seeded: state.detectionSeeded,
        dirty: state.guidedDirty,
      });
      return { ...state, status: action.value, guided: seeded.guided, detectionSeeded: seeded.seeded };
    }
    case 'proposal':
      return {
        ...state,
        proposal: action.value,
        applied: null,
        allowedPermissions: [],
        error: null,
      };
    case 'permission': {
      const allowed = action.allowed
        ? [...new Set([...state.allowedPermissions, action.permission])]
        : state.allowedPermissions.filter((permission) => permission !== action.permission);
      return { ...state, allowedPermissions: allowed };
    }
    case 'busy':
      return { ...state, busy: action.value };
    case 'applying':
      return { ...state, applying: action.value };
    case 'applied':
      return { ...state, applied: action.value, error: null };
    case 'error':
      return { ...state, error: action.value };
    default:
      return state;
  }
}
