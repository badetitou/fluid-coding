import type { SetupStatus } from '@fluid-coding/contracts';

/** Only the server can tell us whether a project is configured; mock mode stays on the demo map. */
export function shouldOpenSetup(
  pathname: string,
  status: Pick<SetupStatus, 'needsSetup' | 'requiresProjectSelection'> | null,
): boolean {
  return status?.needsSetup === true
    && status.requiresProjectSelection !== true
    && pathname !== '/setup';
}

export function shouldOpenWelcome(
  pathname: string,
  status: Pick<SetupStatus, 'requiresProjectSelection'> | null,
): boolean {
  return status?.requiresProjectSelection === true
    && pathname !== '/welcome'
    && pathname !== '/setup';
}

/** When status cannot be read, never trap the user on a setup page that cannot work. */
export const setupUnavailableStatus: SetupStatus = {
  needsSetup: false,
  requiresProjectSelection: false,
  projects: [],
  availablePlugins: [],
  llmAvailable: false,
  detectedWorkspace: null,
};
