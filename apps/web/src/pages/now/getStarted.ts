import type { GeneralSettingsView, Now } from '@fluid-coding/contracts';

// "Done" is derived from data the server already serves; no flag is stored (rule 6).
// An agent session that ever existed is durable proof the project is not new, so completion is
// sticky: an idle established project never shows the checklist again.

export type StepId = 'agent' | 'task' | 'work';

export interface GetStartedStep {
  id: StepId;
  label: string;
  done: boolean;
}

/** Null while either source is unknown, so the card never flashes before the data arrives. */
export function getStartedSteps(
  now: Now | null,
  settings: GeneralSettingsView | null,
  sessionCount: number,
): GetStartedStep[] | null {
  if (!now || !settings) return null;
  const working = now.currentTask !== null || now.currentAgent !== null || sessionCount > 0;
  return [
    { id: 'agent', label: 'Connect an agent', done: settings.providers.some((p) => p.detected) },
    {
      id: 'task',
      label: 'Describe your first task',
      done: working || now.nextTask !== null || now.reviewQueue.inReviewTasks.count > 0,
    },
    { id: 'work', label: 'Start work', done: working },
  ];
}

/** The checklist shows until work has started; it then disappears for good. */
export function showGetStarted(steps: GetStartedStep[] | null): steps is GetStartedStep[] {
  return steps !== null && !steps.every((step) => step.done);
}

/** The first undone step is the one with an action. */
export function currentStep(steps: GetStartedStep[]): StepId | null {
  return steps.find((step) => !step.done)?.id ?? null;
}
