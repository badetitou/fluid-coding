import { useCallback, useEffect, useReducer } from 'react';
import {
  setupGuidedInputSchema,
  setupRequestSchema,
  type SetupApplyResult,
  type SetupGuidedInput,
  type SetupProposal,
  type SetupRequest,
  type SetupStatus,
} from '@fluid-coding/contracts';
import { setupApi } from '../api/setup';
import { seedGuidedFromDetection } from '../app/setupSeed';
import { errorMessage } from '../lib/agentWorkbench';
import {
  mergeProposal,
  missingPermissions,
  togglePlugin as togglePluginInProposal,
  type ProposalPatch,
  type SetupMode,
} from '../lib/setup';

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

type SetupAction =
  | { type: 'mode'; value: SetupMode }
  | { type: 'guided'; value: Partial<SetupGuidedInput> }
  | { type: 'chatText'; value: string }
  | { type: 'status'; value: SetupStatus }
  | { type: 'proposal'; value: SetupProposal }
  | { type: 'permission'; permission: string; allowed: boolean }
  | { type: 'busy'; value: boolean }
  | { type: 'applying'; value: boolean }
  | { type: 'applied'; value: SetupApplyResult }
  | { type: 'error'; value: string | null };

const initialState: SetupState = {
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

function setupReducer(state: SetupState, action: SetupAction): SetupState {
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

export interface SetupController {
  state: SetupState;
  setMode(mode: SetupMode): void;
  patchGuided(patch: Partial<SetupGuidedInput>): void;
  setChatText(text: string): void;
  propose(): Promise<void>;
  editProposal(patch: ProposalPatch): void;
  togglePlugin(pluginId: string): void;
  setPermission(permission: string, allowed: boolean): void;
  apply(): Promise<void>;
}

/** The single controller shared by the guided form, chat form and review section. */
export function useSetup(): SetupController {
  const [state, dispatch] = useReducer(setupReducer, initialState);

  useEffect(() => {
    let active = true;
    setupApi
      .status()
      .then((status) => {
        if (active) dispatch({ type: 'status', value: status });
      })
      .catch((error: unknown) => {
        if (active) dispatch({ type: 'error', value: errorMessage(error) });
      });
    return () => {
      active = false;
    };
  }, []);

  const propose = useCallback(async () => {
    let request: SetupRequest;
    try {
      if (state.mode === 'guided') {
        if (!state.guided.name.trim() || !state.guided.root.trim()) {
          dispatch({ type: 'error', value: 'Enter a project name and root path before proposing.' });
          return;
        }
        request = setupRequestSchema.parse({ mode: 'guided', guided: state.guided });
      } else {
        if (!state.chatText.trim()) {
          dispatch({ type: 'error', value: 'Describe the project you want to set up.' });
          return;
        }
        request = setupRequestSchema.parse({
          mode: 'chat',
          text: state.chatText,
          // Chat derives repos, languages and plugins from the text and the scan.
          guided: setupGuidedInputSchema.parse({
            name: state.guided.name,
            root: state.guided.root,
            trust: state.guided.trust,
            taskProvider: state.guided.taskProvider,
          }),
        });
      }
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
      return;
    }
    dispatch({ type: 'error', value: null });
    dispatch({ type: 'busy', value: true });
    try {
      dispatch({ type: 'proposal', value: await setupApi.propose(request) });
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    } finally {
      dispatch({ type: 'busy', value: false });
    }
  }, [state.mode, state.guided, state.chatText]);

  const editProposal = useCallback(
    (patch: ProposalPatch) => {
      if (!state.proposal) return;
      try {
        dispatch({ type: 'proposal', value: mergeProposal(state.proposal, patch) });
      } catch (error) {
        dispatch({ type: 'error', value: errorMessage(error) });
      }
    },
    [state.proposal],
  );

  const togglePlugin = useCallback(
    (pluginId: string) => {
      if (!state.proposal) return;
      try {
        const knownIds = state.status?.availablePlugins.map((plugin) => plugin.id);
        dispatch({
          type: 'proposal',
          value: togglePluginInProposal(state.proposal, pluginId, knownIds),
        });
      } catch (error) {
        dispatch({ type: 'error', value: errorMessage(error) });
      }
    },
    [state.proposal, state.status],
  );

  const apply = useCallback(async () => {
    if (!state.proposal) return;
    const missing = missingPermissions(
      state.proposal,
      state.allowedPermissions,
      state.status?.availablePlugins ?? [],
    );
    if (missing.length) {
      dispatch({ type: 'error', value: `Allow these permissions before applying: ${missing.join(', ')}.` });
      return;
    }
    dispatch({ type: 'applying', value: true });
    try {
      const result = await setupApi.apply({
        proposal: state.proposal,
        allowPermissions: state.allowedPermissions,
      });
      dispatch({ type: 'applied', value: result });
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    } finally {
      dispatch({ type: 'applying', value: false });
    }
  }, [state.proposal, state.allowedPermissions, state.status]);

  return {
    state,
    setMode: (mode) => dispatch({ type: 'mode', value: mode }),
    patchGuided: (patch) => dispatch({ type: 'guided', value: patch }),
    setChatText: (text) => dispatch({ type: 'chatText', value: text }),
    propose,
    editProposal,
    togglePlugin,
    setPermission: (permission, allowed) => dispatch({ type: 'permission', permission, allowed }),
    apply,
  };
}
